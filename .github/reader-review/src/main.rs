mod manuscript;
mod reader;
mod report;

use std::{env, fs, io::Write};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const INPUT_LIMIT: usize = 120_000;

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let head = env::var("HEAD_SHA")?;
    if !manuscript::object_id(&head) {
        return Err("Invalid head commit".into());
    }
    match args.as_slice() {
        [cmd] if cmd == "prepare" => {
            let groups = manuscript::select(&env::var("BASE_SHA")?, &head)?;
            println!("{}", serde_json::to_string(&groups)?);
        }
        [cmd, plan] if cmd == "review" => {
            let groups = serde_json::from_reader(fs::File::open(plan)?)?;
            let guide = fs::read_to_string("docs/reader-review.md")?;
            let report = reader::review(groups, &guide)?;
            report.write(&head)?;
            if let Some(output) = env::var_os("GITHUB_OUTPUT") {
                writeln!(
                    fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(output)?,
                    "complete={}",
                    report.complete()
                )?;
            }
        }
        _ => return Err("Expected prepare or review <plan>".into()),
    }
    Ok(())
}
