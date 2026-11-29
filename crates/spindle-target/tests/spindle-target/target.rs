use std::collections::BTreeSet;
use std::io::Read;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::fd::{BorrowedFd, RawFd};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ess_compiler::ir::{ResolvedBody, ResolvedTypeRef};
use spindle_capability::{Admission, Capability, Environment, derive};
use spindle_target::{
    Artifact, EnvironmentAdmission, Exit, LaunchError, LaunchPlan, Launcher, Peer, Placement,
    ProcessLauncher, Refusal, ResourceKind, Resources, Running, StartError, Target, TargetKind,
    TargetState, place, start,
};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn environment(name: &str) -> Environment {
    let path = repository().join(format!("examples/environments/{name}.toml"));
    let text = std::fs::read_to_string(&path).expect("the environment document reads");
    Environment::parse(&text).expect("the environment parses")
}

fn admission(specification: &str, component: &str, environment_name: &str) -> EnvironmentAdmission {
    let loaded = spindle_spec::load(&repository().join(specification)).expect("compiles");
    let requirements = derive(&loaded.ir, Some(component)).expect("the component exists");
    EnvironmentAdmission::decide(&requirements, &environment(environment_name))
}

fn target(kind: TargetKind, environment: &str, ceiling: Resources) -> Target {
    Target {
        id: "target-1".to_owned(),
        kind,
        environment: environment.to_owned(),
        ceiling,
        state: TargetState::Available,
    }
}

fn address(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

fn plan(instance_id: &str, settings: &[(&str, &str)], request: Resources) -> LaunchPlan {
    LaunchPlan {
        instance_id: instance_id.to_owned(),
        component: "rally-table".to_owned(),
        settings: settings
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        artifact: Artifact::HostBinary {
            path: PathBuf::from(env!("CARGO_BIN_EXE_spindle-target-fixture")),
            args: vec!["--table".to_owned(), "one".to_owned()],
        },
        request,
        listen: address(7100),
        peers: vec![
            Peer {
                component: "rally-player-west".to_owned(),
                address: address(7101),
            },
            Peer {
                component: "rally-player-east".to_owned(),
                address: address(7102),
            },
        ],
    }
}

#[derive(Default)]
struct Recording {
    launched: Vec<Resources>,
}

impl Launcher for Recording {
    fn kind(&self) -> TargetKind {
        TargetKind::QemuMicrovm
    }

    fn enforces(&self) -> BTreeSet<ResourceKind> {
        ResourceKind::ALL.into_iter().collect()
    }

    fn launch(&mut self, plan: &LaunchPlan) -> Result<Box<dyn Running>, LaunchError> {
        self.launched.push(plan.request);
        Err(LaunchError::InvalidPlan(
            "the recording launcher starts nothing".to_owned(),
        ))
    }
}

fn console_text(running: &dyn Running, until: &str) -> String {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let text = std::fs::read_to_string(running.console()).unwrap_or_default();
        if text.contains(until) || Instant::now() > deadline {
            return text;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_request_above_the_ceiling_is_refused_before_launch() {
    let admitted = admission("examples/rally/ess", "rally-table", "microvm");
    assert!(admitted.admission.is_admitted(), "{admitted:?}");
    let microvm = target(
        TargetKind::QemuMicrovm,
        "microvm",
        Resources {
            vcpus: 1,
            memory_mib: 128,
            disk_mib: 64,
        },
    );
    let request = Resources {
        vcpus: 2,
        memory_mib: 512,
        disk_mib: 64,
    };

    let expected = vec![
        Refusal::AboveCeiling {
            resource: ResourceKind::Vcpus,
            requested: 2,
            ceiling: 1,
        },
        Refusal::AboveCeiling {
            resource: ResourceKind::Memory,
            requested: 512,
            ceiling: 128,
        },
    ];
    assert_eq!(
        place(&microvm, &request, &admitted),
        Placement::Refused {
            reasons: expected.clone()
        }
    );

    let mut launcher = Recording::default();
    match start(
        &mut launcher,
        &microvm,
        &admitted,
        &plan("table-1", &[], request),
    ) {
        Err(StartError::Refused(reasons)) => assert_eq!(reasons, expected),
        Err(other) => panic!("expected a refusal, got {other}"),
        Ok(_) => panic!("expected a refusal, got a running instance"),
    }
    assert!(
        launcher.launched.is_empty(),
        "a refused instance is never launched"
    );

    let within = Resources {
        vcpus: 1,
        memory_mib: 128,
        disk_mib: 64,
    };
    assert_eq!(
        place(&microvm, &within, &admitted),
        Placement::Placed { request: within }
    );
    assert!(
        start(
            &mut launcher,
            &microvm,
            &admitted,
            &plan("table-1", &[], within)
        )
        .is_err()
    );
    assert_eq!(
        launcher.launched,
        vec![within],
        "a placed instance reaches the launcher"
    );
}

#[test]
fn an_instance_whose_environment_refuses_its_component_is_refused() {
    let refused = admission("ess", "spindle-control", "microvm");
    assert_eq!(refused.environment, "microvm");
    let Admission::Refused { missing } = &refused.admission else {
        panic!("microvm should refuse spindle-control: {refused:?}");
    };
    assert_eq!(
        missing,
        &vec![
            Capability::new("external.spindle.deployment.DecideAdmission.refused"),
            Capability::new("external.spindle.placement.PlaceInstance.above-ceiling"),
            Capability::new("external.spindle.placement.PlaceInstance.environment-mismatch"),
            Capability::new("external.spindle.placement.PlaceInstance.not-admitted"),
            Capability::new("external.spindle.placement.PlaceInstance.target-retired"),
            Capability::new("external.spindle.placement.PlanInstance.not-admitted"),
        ]
    );

    let mut microvm = target(TargetKind::QemuMicrovm, "microvm", Resources::default());
    assert_eq!(
        place(&microvm, &Resources::default(), &refused),
        Placement::Refused {
            reasons: vec![Refusal::NotAdmitted {
                missing: missing.clone()
            }]
        }
    );

    microvm.state = TargetState::Retired;
    let over = Resources {
        vcpus: 1,
        ..Resources::default()
    };
    let Placement::Refused { reasons } = place(&microvm, &over, &refused) else {
        panic!("a retired target places nothing");
    };
    assert_eq!(
        reasons,
        vec![
            Refusal::TargetRetired,
            Refusal::NotAdmitted {
                missing: missing.clone()
            },
            Refusal::AboveCeiling {
                resource: ResourceKind::Vcpus,
                requested: 1,
                ceiling: 0,
            },
        ],
        "every reason is named, not only the first"
    );
    assert_eq!(
        reasons[1].to_string(),
        "the target's environment does not provide \
         external.spindle.deployment.DecideAdmission.refused, \
         external.spindle.placement.PlaceInstance.above-ceiling, \
         external.spindle.placement.PlaceInstance.environment-mismatch, \
         external.spindle.placement.PlaceInstance.not-admitted, \
         external.spindle.placement.PlaceInstance.target-retired, \
         external.spindle.placement.PlanInstance.not-admitted"
    );

    let mut launcher = Recording::default();
    let result = start(
        &mut launcher,
        &target(TargetKind::QemuMicrovm, "microvm", Resources::default()),
        &refused,
        &plan("control-1", &[], Resources::default()),
    );
    assert!(matches!(result, Err(StartError::Refused(_))));
    assert!(launcher.launched.is_empty());
}

#[test]
fn an_admission_decided_for_another_environment_is_refused() {
    let laptop = admission("examples/rally/ess", "rally-table", "laptop");
    assert!(laptop.admission.is_admitted(), "{laptop:?}");
    let microvm = target(TargetKind::QemuMicrovm, "microvm", Resources::default());

    let mismatch = Refusal::EnvironmentMismatch {
        target: "microvm".to_owned(),
        admitted: "laptop".to_owned(),
    };
    assert_eq!(
        place(&microvm, &Resources::default(), &laptop),
        Placement::Refused {
            reasons: vec![mismatch.clone()]
        }
    );
    assert_eq!(
        mismatch.to_string(),
        "the admission was decided for environment laptop, and the target provides microvm"
    );

    let refused_elsewhere = admission("ess", "spindle-control", "microvm");
    let laptop_target = target(TargetKind::QemuMicrovm, "laptop", Resources::default());
    assert_eq!(
        place(&laptop_target, &Resources::default(), &refused_elsewhere),
        Placement::Refused {
            reasons: vec![Refusal::EnvironmentMismatch {
                target: "laptop".to_owned(),
                admitted: "microvm".to_owned(),
            }]
        },
        "another environment's missing capabilities say nothing about this one"
    );

    let mut launcher = Recording::default();
    assert!(matches!(
        start(
            &mut launcher,
            &microvm,
            &laptop,
            &plan("table-1", &[], Resources::default())
        ),
        Err(StartError::Refused(reasons)) if reasons == vec![mismatch.clone()]
    ));
    assert!(launcher.launched.is_empty());
}

#[test]
fn a_zero_request_is_held_to_the_target_ceiling() {
    let admitted = admission("examples/rally/ess", "rally-table", "microvm");
    let microvm = target(
        TargetKind::QemuMicrovm,
        "microvm",
        Resources {
            vcpus: 2,
            memory_mib: 256,
            disk_mib: 0,
        },
    );
    let request = Resources {
        vcpus: 0,
        memory_mib: 128,
        disk_mib: 0,
    };
    let resolved = Resources {
        vcpus: 2,
        memory_mib: 128,
        disk_mib: 0,
    };
    assert_eq!(
        place(&microvm, &request, &admitted),
        Placement::Placed { request: resolved },
        "an unasked resource takes the ceiling; a zero ceiling stays zero"
    );

    let mut launcher = Recording::default();
    assert!(
        start(
            &mut launcher,
            &microvm,
            &admitted,
            &plan("table-1", &[], request)
        )
        .is_err()
    );
    assert_eq!(
        launcher.launched,
        vec![resolved],
        "the launcher receives the resolved request, so it enforces the ceiling"
    );

    let zero = target(TargetKind::QemuMicrovm, "microvm", Resources::default());
    assert_eq!(
        place(&zero, &Resources::default(), &admitted),
        Placement::Placed {
            request: Resources::default()
        }
    );
}

#[test]
fn the_process_launcher_starts_and_stops_an_instance_and_reports_its_exit() {
    let consoles = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("tempdir");
    let mut launcher = ProcessLauncher::new(consoles.path()).with_grace(Duration::from_secs(5));
    assert_eq!(launcher.kind(), TargetKind::Process);

    let host = target(TargetKind::Process, "laptop", Resources::default());
    let admitted = admission("examples/rally/ess", "rally-table", "laptop");
    let mut serving = start(
        &mut launcher,
        &host,
        &admitted,
        &plan(
            "table-1",
            &[("match-id", "m1"), ("points", "5")],
            Resources::default(),
        ),
    )
    .expect("the instance starts");
    assert_eq!(serving.instance_id(), "table-1");
    assert_eq!(serving.console(), consoles.path().join("table-1.log"));

    let text = console_text(serving.as_ref(), "ready");
    for line in [
        "arg --table",
        "arg one",
        "env SPINDLE_COMPONENT=rally-table",
        "env SPINDLE_INSTANCE_ID=table-1",
        "env SPINDLE_LISTEN=127.0.0.1:7100",
        "env SPINDLE_PEER_RALLY_PLAYER_EAST=127.0.0.1:7102",
        "env SPINDLE_PEER_RALLY_PLAYER_WEST=127.0.0.1:7101",
        "env SPINDLE_SETTING_MATCH_ID=m1",
        "env SPINDLE_SETTING_POINTS=5",
        "ready",
    ] {
        assert!(
            text.lines().any(|candidate| candidate == line),
            "{line:?} missing from the console:\n{text}"
        );
    }

    assert_eq!(
        serving.wait(Duration::from_millis(100)).expect("waits"),
        None,
        "the instance runs until it is stopped"
    );
    let stopped = serving.stop().expect("stops");
    assert_eq!(
        stopped,
        Exit {
            code: None,
            signal: Some(15)
        }
    );
    assert_eq!(serving.stop().expect("stops again"), stopped);

    let mut exiting = start(
        &mut launcher,
        &host,
        &admitted,
        &plan(
            "table-2",
            &[("mode", "exit"), ("exit_code", "3")],
            Resources::default(),
        ),
    )
    .expect("the instance starts");
    let exit = exiting
        .wait(Duration::from_secs(10))
        .expect("waits")
        .expect("the instance exits on its own");
    assert_eq!(
        exit,
        Exit {
            code: Some(3),
            signal: None
        }
    );
    assert_eq!(exiting.stop().expect("stop after exit"), exit);
}

/// `story:run-reads-cloudspec-environment`: a launcher running inside a cloudspec-generated
/// deployment hands its instances none of the `CLOUDSPEC_ESS_*` variables it was started with, as
/// it hands none of its own `SPINDLE_*` ones: `run --component` reads `CLOUDSPEC_ESS_PORT` as
/// `--port`, which it refuses, so each instance would exit 2.
#[test]
fn the_process_launcher_hands_no_cloudspec_variable_to_an_instance() {
    for (name, value) in [
        ("CLOUDSPEC_ESS_PORT", "8080"),
        ("CLOUDSPEC_ESS_SYSTEM_DIR", "/etc/cloudspec/ess-system"),
        ("CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN", "launcher-token"),
    ] {
        // SAFETY: nextest runs this case in a process of its own; no other thread reads the
        // environment while it is set.
        unsafe { std::env::set_var(name, value) };
    }
    let consoles = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("tempdir");
    let mut launcher = ProcessLauncher::new(consoles.path()).with_grace(Duration::from_secs(5));
    let host = target(TargetKind::Process, "laptop", Resources::default());
    let admitted = admission("examples/rally/ess", "rally-table", "laptop");
    let mut serving = start(
        &mut launcher,
        &host,
        &admitted,
        &plan("table-1", &[], Resources::default()),
    )
    .expect("the instance starts");
    let text = console_text(serving.as_ref(), "ready");
    assert!(
        text.contains("ready"),
        "the instance printed its variables:\n{text}"
    );
    assert!(
        text.lines()
            .any(|line| line == "env SPINDLE_COMPONENT=rally-table"),
        "the instance's own variables are handed:\n{text}"
    );
    assert!(
        !text.contains("CLOUDSPEC_ESS_"),
        "no CLOUDSPEC_ESS_* variable reaches the instance:\n{text}"
    );
    serving.stop().expect("stops");
}

/// Every descriptor this process holds without close-on-exec: what any child it starts inherits,
/// whatever its launcher does.
fn inherited_by_any_child() -> BTreeSet<RawFd> {
    let listed = std::fs::read_dir("/dev/fd")
        .expect("/dev/fd")
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse::<RawFd>().ok())
        .collect::<Vec<_>>();
    listed
        .into_iter()
        .filter(|descriptor| {
            // SAFETY: the descriptor is only borrowed for one `fcntl`, which fails on a closed one.
            let borrowed = unsafe { BorrowedFd::borrow_raw(*descriptor) };
            rustix::io::fcntl_getfd(borrowed)
                .is_ok_and(|flags| !flags.contains(rustix::io::FdFlags::CLOEXEC))
        })
        .collect()
}

/// What the listener at `address` answers one connection, within ten seconds.
fn answered_by(address: SocketAddr) -> String {
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(10))
        .unwrap_or_else(|error| panic!("connecting to {address}: {error}"));
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .expect("a read timeout");
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    answer.trim().to_owned()
}

/// story:control-binds-instance-listeners D3: the link listener and the ingress handed to the
/// process launcher for one instance reach the child on descriptors 3 and 4, named by
/// `SPINDLE_LISTEN_FD` and `SPINDLE_INGRESS_FD`, and no other copy of them does. The ingress is
/// bound first, so in a process with nothing else open the two sit on the very descriptors the
/// child must swap.
#[test]
fn two_handed_listeners_keep_their_descriptors() {
    let consoles = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("tempdir");
    let ingress = TcpListener::bind("127.0.0.1:0").expect("the ingress binds");
    let link = TcpListener::bind("127.0.0.1:0").expect("the link listener binds");
    let ingress_address = ingress.local_addr().expect("bound");
    let link_address = link.local_addr().expect("bound");
    let inherited = inherited_by_any_child();
    let mut launcher = ProcessLauncher::new(consoles.path());
    let mut listening = plan(
        "listeners-0",
        &[("mode", "listeners")],
        Resources::default(),
    );
    listening.listen = link_address;
    launcher.hand("listeners-0", link, Some(ingress));
    let mut running = launcher.launch(&listening).expect("the instance starts");
    let console = console_text(running.as_ref(), "ready");
    for variable in ["SPINDLE_LISTEN_FD=3", "SPINDLE_INGRESS_FD=4"] {
        assert!(
            console
                .lines()
                .any(|line| line == format!("env {variable}")),
            "the child has no {variable}:\n{console}"
        );
    }
    let open = console
        .lines()
        .filter_map(|line| line.strip_prefix("open ")?.parse::<RawFd>().ok())
        .collect::<BTreeSet<_>>();
    assert!(
        open.is_subset(&inherited),
        "the child holds descriptors {:?} of its parent beyond 0-4 (any child inherits {inherited:?}):\n{console}",
        open.difference(&inherited).collect::<Vec<_>>()
    );
    assert_eq!(answered_by(link_address), "fd 3", "{console}");
    assert_eq!(answered_by(ingress_address), "fd 4", "{console}");
    running.stop().expect("the instance stops");
}

#[test]
fn a_launcher_refuses_a_resource_it_cannot_enforce() {
    let consoles = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("tempdir");
    let mut launcher = ProcessLauncher::new(consoles.path());
    assert!(launcher.enforces().is_empty());

    for (request, kind) in [
        (
            Resources {
                vcpus: 1,
                ..Resources::default()
            },
            ResourceKind::Vcpus,
        ),
        (
            Resources {
                memory_mib: 256,
                disk_mib: 64,
                ..Resources::default()
            },
            ResourceKind::Memory,
        ),
        (
            Resources {
                disk_mib: 64,
                ..Resources::default()
            },
            ResourceKind::Disk,
        ),
    ] {
        match launcher.launch(&plan("table-1", &[], request)) {
            Err(LaunchError::Unenforced(refused)) => assert_eq!(refused, kind),
            Err(other) => panic!("expected Unenforced({kind}), got {other}"),
            Ok(_) => panic!("expected Unenforced({kind}), got a running instance"),
        }
    }
    assert!(
        !consoles.path().join("table-1.log").exists(),
        "nothing started, so no console was written"
    );

    let admitted = admission("examples/rally/ess", "rally-table", "laptop");
    let memory_only = target(
        TargetKind::Process,
        "laptop",
        Resources {
            memory_mib: 1024,
            ..Resources::default()
        },
    );
    let request = Resources {
        memory_mib: 256,
        ..Resources::default()
    };
    assert_eq!(
        place(&memory_only, &request, &admitted),
        Placement::Placed { request }
    );
    assert!(matches!(
        start(
            &mut launcher,
            &memory_only,
            &admitted,
            &plan("table-1", &[], request)
        ),
        Err(StartError::Launch(LaunchError::Unenforced(
            ResourceKind::Memory
        )))
    ));

    let capped = target(
        TargetKind::Process,
        "laptop",
        Resources {
            vcpus: 4,
            ..Resources::default()
        },
    );
    assert!(
        matches!(
            start(
                &mut launcher,
                &capped,
                &admitted,
                &plan("table-1", &[], Resources::default())
            ),
            Err(StartError::Launch(LaunchError::Unenforced(
                ResourceKind::Vcpus
            )))
        ),
        "a ceiling resolves an unasked resource, and the process launcher cannot hold it"
    );

    assert!(matches!(
        launcher.launch(&LaunchPlan {
            artifact: Artifact::Guest {
                kernel: PathBuf::from("vmlinux"),
                initramfs: PathBuf::from("initramfs.cpio"),
                cmdline: String::new(),
            },
            ..plan("table-1", &[], Resources::default())
        }),
        Err(LaunchError::UnsupportedArtifact {
            launcher: TargetKind::Process,
            ..
        })
    ));

    assert!(matches!(
        start(
            &mut Recording::default(),
            &memory_only,
            &admitted,
            &plan("table-1", &[], Resources::default())
        ),
        Err(StartError::WrongLauncher {
            target: TargetKind::Process,
            launcher: TargetKind::QemuMicrovm
        })
    ));
}

fn declared_type<'ir>(ir: &'ir spindle_spec::EssIr, name: &str) -> &'ir ResolvedBody {
    ir.types()
        .iter()
        .find(|(candidate, _)| candidate.to_string() == name)
        .map(|(_, declared)| &declared.body)
        .unwrap_or_else(|| panic!("the specification declares {name}"))
}

#[test]
fn target_kind_resources_and_exit_mirror_the_specification() {
    let loaded = spindle_spec::load(&repository().join("ess")).expect("compiles");

    let declared = declared_type(&loaded.ir, "spindle.placement.Resources");
    let ResolvedBody::Struct { fields, .. } = declared else {
        panic!("Resources is a struct: {declared:?}");
    };
    assert_eq!(
        fields
            .iter()
            .map(|field| field.name.as_str())
            .collect::<Vec<_>>(),
        ResourceKind::ALL
            .iter()
            .map(|kind| kind.field())
            .collect::<Vec<_>>()
    );

    let declared = declared_type(&loaded.ir, "spindle.placement.TargetKind");
    let ResolvedBody::Enum { variants } = declared else {
        panic!("TargetKind is an enum: {declared:?}");
    };
    assert_eq!(
        variants
            .iter()
            .map(|variant| variant.name.as_str())
            .collect::<Vec<_>>(),
        TargetKind::ALL
            .iter()
            .map(|kind| kind.as_str())
            .collect::<Vec<_>>()
    );

    let exited = loaded
        .ir
        .events()
        .iter()
        .find(|(name, _)| name.to_string() == "spindle.placement.InstanceExited")
        .map(|(_, event)| event)
        .expect("spindle.placement declares InstanceExited");
    let exit = serde_json::to_value(Exit {
        code: None,
        signal: None,
    })
    .expect("serialises");
    let mut expected: Vec<&str> = vec!["instance_id"];
    expected.extend(
        exit.as_object()
            .expect("an object")
            .keys()
            .map(String::as_str),
    );
    assert_eq!(
        exited
            .fields
            .iter()
            .map(|field| field.name.as_str())
            .collect::<Vec<_>>(),
        expected,
        "InstanceExited carries what Exit reports"
    );
    for field in exited.fields.iter().skip(1) {
        assert!(
            matches!(field.type_ref, ResolvedTypeRef::Optional { .. }),
            "{} is optional, as in Exit: {}",
            field.name,
            field.type_ref
        );
    }
}

/// One example of each listed refusal pattern, from one list: the patterns are the arms of an
/// exhaustive `match` over [`Refusal`], and each example must match its own pattern.
macro_rules! one_of_each {
    ($($pattern:pat => $example:expr),+ $(,)?) => {{
        fn listed(refusal: &Refusal) {
            match refusal {
                $($pattern => {})+
            }
        }
        let every = vec![$($example),+];
        let mut examples = every.iter();
        $(
            let example = examples.next().expect("one example per pattern");
            listed(example);
            assert!(
                matches!(example, $pattern),
                "{example:?} is not a {}",
                stringify!($pattern)
            );
        )+
        every
    }};
}

/// One refusal of every variant [`place`] can return. Each variant is one entry of a single list:
/// a variant added to [`Refusal`] is a compile error here until it has an entry, an entry's
/// example must be of its own variant, and a variant listed twice is an unreachable arm, so the
/// list holds every variant once and no refusal escapes the check below.
fn one_refusal_of_each_kind() -> Vec<Refusal> {
    one_of_each![
        Refusal::TargetRetired => Refusal::TargetRetired,
        Refusal::EnvironmentMismatch { .. } => Refusal::EnvironmentMismatch {
            target: "microvm".to_owned(),
            admitted: "laptop".to_owned(),
        },
        Refusal::NotAdmitted { .. } => Refusal::NotAdmitted {
            missing: Vec::new(),
        },
        Refusal::AboveCeiling { .. } => Refusal::AboveCeiling {
            resource: ResourceKind::Vcpus,
            requested: 2,
            ceiling: 1,
        },
    ]
}

/// story:placement-refusals-match-target: every refusal `place` returns is a cause
/// `spindle.placement` names, `PlaceInstance` records each with its own outcome, and the
/// specification's order is the order `place` reports reasons in, so the one cause an instance
/// records is the first reason `place` gives.
#[test]
fn every_refusal_place_returns_is_a_cause_the_specification_records() {
    let loaded = spindle_spec::load(&repository().join("ess")).expect("compiles");

    let declared = declared_type(&loaded.ir, "spindle.placement.RefusalCause");
    let ResolvedBody::Enum { variants } = declared else {
        panic!("RefusalCause is an enum: {declared:?}");
    };
    let causes = variants
        .iter()
        .map(|variant| variant.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        one_refusal_of_each_kind()
            .iter()
            .map(Refusal::cause)
            .collect::<Vec<_>>(),
        causes,
        "RefusalCause names every refusal spindle-target returns, in the order place decides them"
    );

    let ir: serde_json::Value =
        serde_json::from_str(&loaded.ir.to_canonical_json()).expect("the IR is JSON");
    let recorded = ir["commands"]["spindle.placement.PlaceInstance"]["outcomes"]
        .as_array()
        .expect("PlaceInstance declares outcomes")
        .iter()
        .flat_map(|outcome| outcome["sets"].as_array().cloned().unwrap_or_default())
        .filter(|set| set["target"] == "refusal")
        .map(|set| {
            set["value"]["value"]
                .as_str()
                .unwrap_or_default()
                .to_owned()
        })
        .collect::<Vec<_>>();
    assert_eq!(
        recorded, causes,
        "PlaceInstance records each cause with its own outcome, in RefusalCause's order"
    );

    let mut retired = target(
        TargetKind::QemuMicrovm,
        "microvm",
        Resources {
            vcpus: 1,
            ..Resources::default()
        },
    );
    retired.state = TargetState::Retired;
    let over = Resources {
        vcpus: 2,
        ..Resources::default()
    };
    for admitted in ["laptop", "microvm"] {
        let admission = EnvironmentAdmission {
            environment: admitted.to_owned(),
            admission: Admission::Refused {
                missing: Vec::new(),
            },
        };
        let Placement::Refused { reasons } = place(&retired, &over, &admission) else {
            panic!("a retired target places nothing");
        };
        let positions = reasons
            .iter()
            .map(|reason| {
                causes
                    .iter()
                    .position(|cause| *cause == reason.cause())
                    .unwrap_or_else(|| panic!("{} is a declared cause", reason.cause()))
            })
            .collect::<Vec<_>>();
        assert_eq!(positions.len(), 3, "{reasons:?}");
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "place reports reasons in RefusalCause's order: {reasons:?}"
        );
    }
}
