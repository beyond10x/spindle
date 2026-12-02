//! `spindle-kpi`: record a measurement, measure a test run's report, check the measurements of a
//! job against the baseline, take measured values into the baseline, seed a sampled figure, set its
//! band again from its spread. Run from the workspace root. Exit 0 passes, 1 is a violation, 2 a
//! refusal (a document that does not parse, an unknown id, a stale measurement to take, a worse
//! value or a wider band without a decision, a seed of fewer than 20 runs, a report that names no
//! test, a measurement directory of a check or take that does not exist or holds no measurement of
//! a figure of its lanes and job).

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result, anyhow, bail};
use clap::{Parser, Subcommand};
use spindle_kpi::baseline::{Reband, Seed, Take};
use spindle_kpi::rules::Check;
use spindle_kpi::{Paths, ci_run, parse_job, record};

#[derive(Parser)]
#[command(
    name = "spindle-kpi",
    about = "Spindle's key figures: record, check, take, seed and reband"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Write one measurement target/kpi/measured/<id>.json with the commit HEAD and GITHUB_RUN_ID
    Record {
        /// A variant of a lane enum spindle.kpi_<lane>.Figure
        id: String,
        /// The value, an integer
        #[arg(allow_negative_numbers = true, required_unless_present_any = ["from_file", "bytes_of"])]
        value: Option<String>,
        /// A file holding one integer
        #[arg(long, conflicts_with_all = ["value", "bytes_of"])]
        from_file: Option<PathBuf>,
        /// The bytes of these files, a directory summed
        #[arg(long, num_args = 1.., conflicts_with = "value")]
        bytes_of: Vec<PathBuf>,
    },
    /// Read a test run's own report and record its figures
    Measure {
        #[command(subcommand)]
        report: Report,
    },
    /// Hold the measurements of a job and its lanes against the baseline; exit 1 on a violation, a
    /// value worse or better than the baseline by more than its band (band 0: by any unit)
    Check {
        /// The job whose figures are held: gate, macos, docs, postgres, release, release-image
        #[arg(long)]
        job: String,
        /// The lanes held, comma-separated
        #[arg(long, value_delimiter = ',', required = true)]
        lane: Vec<String>,
        /// The revision the baseline is compared with, or none
        #[arg(long)]
        against: String,
        /// The directory of measurements; refused when it does not exist or holds no measurement
        /// of a figure of the job in the lanes held. One downloaded for a run on a build node sits
        /// in the tree, outside target/ and outside every path .gitignore names (for example
        /// kpi-measured/): the build node receives neither
        #[arg(long, default_value = spindle_kpi::MEASURED)]
        measured: PathBuf,
        /// The commit the measurements must be of, instead of HEAD
        #[arg(long)]
        commit: Option<String>,
        /// A figure not measured on purpose (the Gate's test build on a Rust cache miss): neither
        /// missing nor compared; refused when no lane enum holds it. Repeatable, comma-separated
        #[arg(long, value_delimiter = ',')]
        not_held: Vec<String>,
    },
    /// Write measured exact values into the baseline; a worse one only with --authorized-by
    Take {
        /// The lanes taken, comma-separated
        #[arg(long, value_delimiter = ',', required = true)]
        lane: Vec<String>,
        /// Only the figures of this job
        #[arg(long)]
        job: Option<String>,
        /// The directory of measurements; refused when it does not exist or holds no measurement
        /// of a figure of the lanes (of the job, when given). One downloaded for a run on a build
        /// node sits in the tree, outside target/ and outside every path .gitignore names (for
        /// example kpi-measured/): the build node receives neither
        #[arg(long, default_value = spindle_kpi::MEASURED)]
        measured: PathBuf,
        #[arg(long)]
        commit: Option<String>,
        /// The decision a worse value is taken under
        #[arg(long)]
        authorized_by: Option<String>,
    },
    /// Set a sampled figure's value, spread and band from a file of `<run-id> <value>` lines
    Seed {
        #[arg(long)]
        figure: String,
        #[arg(long)]
        runs: PathBuf,
        /// The decision a worse median or a wider band is set under
        #[arg(long)]
        authorized_by: Option<String>,
    },
    /// Set a sampled figure's band from its committed spread by the rule of seed; a wider band
    /// only with --authorized-by, written into the baseline entry
    Reband {
        #[arg(long)]
        figure: String,
        /// The decision a wider band is set under
        #[arg(long)]
        authorized_by: Option<String>,
    },
}

#[derive(Subcommand)]
enum Report {
    /// The output of `cargo nextest list --message-format json`: the tests it runs and the tests
    /// it skips as ignored
    NextestList {
        file: PathBuf,
        /// The figure of the tests run
        #[arg(long)]
        tests: String,
        /// The figure of the tests skipped as ignored
        #[arg(long)]
        skipped: String,
    },
    /// A cargo-nextest JUnit report: the time of its slowest test, in milliseconds
    Junit {
        file: PathBuf,
        /// The figure of the slowest test's time
        #[arg(long)]
        slowest: String,
    },
    /// A Cargo.lock: its [[package]] entries and the names it holds more than once
    Lock {
        file: PathBuf,
        /// The figure of the packages
        #[arg(long)]
        packages: String,
        /// The figure of the names listed more than once (another version or another source)
        #[arg(long)]
        duplicates: String,
    },
}

/// Reads a report and records its figures; nothing is recorded when it is refused.
fn measure(paths: &Paths, report: Report) -> Result<()> {
    let read = |file: &PathBuf| {
        std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))
    };
    let recorded = match report {
        Report::NextestList {
            file,
            tests,
            skipped,
        } => {
            let what = file.display().to_string();
            let counts = spindle_kpi::measure::nextest::counts(&read(&file)?, &what)?;
            println!(
                "kpi: nextest list {what}: {} tests run, {} skipped",
                counts.run, counts.skipped
            );
            vec![(tests, counts.run), (skipped, counts.skipped)]
        }
        Report::Junit { file, slowest } => {
            let what = file.display().to_string();
            let found = spindle_kpi::measure::junit::slowest(&read(&file)?, &what)?;
            let case = &found.case;
            println!(
                "kpi: junit {what}: test cases {}, the slowest {} s: {} {}",
                found.cases, case.time, case.classname, case.name
            );
            vec![(slowest, case.ms)]
        }
        Report::Lock {
            file,
            packages,
            duplicates,
        } => {
            let what = file.display().to_string();
            let counts = spindle_kpi::measure::lock::counts(&read(&file)?, &what)?;
            let names = &counts.duplicates;
            let listed = if names.is_empty() {
                String::new()
            } else {
                format!(": {}", names.join(" "))
            };
            println!(
                "kpi: lock {what}: {} packages, {} names listed more than once (another version or another source){listed}",
                counts.packages,
                names.len()
            );
            let held = i64::try_from(names.len()).context("too many names")?;
            vec![(packages, counts.packages), (duplicates, held)]
        }
    };
    for (id, _) in &recorded {
        if spindle_kpi::lane_of(paths, id)?.is_none() {
            bail!("{id} is a variant of no lane enum spindle.kpi_<lane>.Figure");
        }
    }
    for (id, value) in recorded {
        let path = record::record_in(paths, &id, value)?;
        println!("kpi: recorded {id} {value} in {}", path.display());
    }
    Ok(())
}

/// The run's outcome: true when a check found a violation.
fn run(cli: Cli) -> Result<bool> {
    let paths = Paths::new(".");
    match cli.command {
        Command::Record {
            id,
            value,
            from_file,
            bytes_of,
        } => {
            let value = match (value, from_file) {
                (Some(v), _) => v.trim().parse().map_err(|_| anyhow!("{v} is no integer"))?,
                (None, Some(file)) => spindle_kpi::record::integer_of(&file)?,
                (None, None) if !bytes_of.is_empty() => spindle_kpi::record::bytes_of(&bytes_of)?,
                (None, None) => bail!("record needs a value, --from-file or --bytes-of"),
            };
            let path = record::record_in(&paths, &id, value)?;
            println!("kpi: recorded {id} {value} in {}", path.display());
            Ok(false)
        }
        Command::Measure { report } => {
            measure(&paths, report)?;
            Ok(false)
        }
        Command::Check {
            job,
            lane,
            against,
            measured,
            commit,
            not_held,
        } => {
            let against = (against != "none").then_some(against);
            let check = Check::from_env(parse_job(&job)?, lane.clone(), against, commit, not_held);
            let report = spindle_kpi::rules::check(&paths.with_measured(measured), &check)?;
            for note in &report.notes {
                println!("{note}");
            }
            for violation in &report.violations {
                println!("{violation}");
            }
            println!(
                "kpi: {} violations; job {job}, lanes {}: {} held, {} figures compared",
                report.violations.len(),
                lane.join(","),
                report.held,
                report.compared
            );
            Ok(!report.violations.is_empty())
        }
        Command::Take {
            lane,
            job,
            measured,
            commit,
            authorized_by,
        } => {
            let job = job.as_deref().map(parse_job).transpose()?;
            let take = Take {
                lanes: lane,
                job,
                commit,
                run: ci_run(),
                authorized_by,
            };
            for line in spindle_kpi::baseline::take(&paths.with_measured(measured), &take)? {
                println!("{line}");
            }
            Ok(false)
        }
        Command::Seed {
            figure,
            runs,
            authorized_by,
        } => {
            for line in spindle_kpi::baseline::seed(
                &paths,
                &Seed {
                    figure,
                    runs,
                    authorized_by,
                },
            )? {
                println!("{line}");
            }
            Ok(false)
        }
        Command::Reband {
            figure,
            authorized_by,
        } => {
            for line in spindle_kpi::baseline::reband(
                &paths,
                &Reband {
                    figure,
                    authorized_by,
                },
            )? {
                println!("{line}");
            }
            Ok(false)
        }
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(false) => ExitCode::SUCCESS,
        Ok(true) => ExitCode::from(1),
        Err(error) => {
            eprintln!("kpi: refused: {error:#}");
            ExitCode::from(2)
        }
    }
}
