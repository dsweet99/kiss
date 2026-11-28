use clap::Subcommand;
use std::path::PathBuf;

#[derive(Subcommand, Debug)]
pub enum Commands {
    #[command(
        about = "Run static complexity, graph, duplicate, comment, and doc checks",
        after_help = "If .kissconfig is missing, writes the default config, then raises Python and Rust thresholds so those checks pass."
    )]
    Check {
        #[arg(
            default_value = ".",
            value_name = "PATH",
            help = "Codebase root, optionally followed by focus paths"
        )]
        paths: Vec<String>,
        #[arg(long, value_name = "PREFIX", help = "Path prefix to exclude")]
        ignore: Vec<String>,
        #[arg(long, help = "Print analysis stage timings")]
        timing: bool,
    },
    #[command(about = "Show metric statistics for the codebase")]
    Stats {
        #[arg(
            default_value = ".",
            value_name = "PATH",
            help = "Files or directories to analyze"
        )]
        paths: Vec<String>,
        #[arg(
            long,
            value_name = "N",
            default_missing_value = "10",
            num_args = 0..=1,
            require_equals = true,
            help = "Print top-N units per metric (default 10)"
        )]
        all: Option<usize>,
        #[arg(long, help = "Print a table of all metric values")]
        table: bool,
        #[arg(long, value_name = "PREFIX", help = "Path prefix to exclude")]
        ignore: Vec<String>,
    },
    #[command(about = "Detect duplicate code blocks")]
    Dry {
        #[arg(default_value = ".", help = "Root path to scan")]
        path: String,
        #[arg(value_name = "FILTER_FILES", help = "Limit comparison to these files")]
        filter_files: Vec<String>,
        #[arg(
            long,
            default_value = "3",
            value_parser = parse_positive_usize,
            help = "Shingle size for similarity hashing (at least 1)"
        )]
        shingle_size: usize,
        #[arg(
            long,
            default_value = "100",
            value_parser = parse_positive_usize,
            help = "MinHash permutation count (at least 1)"
        )]
        minhash_size: usize,
        #[arg(
            long,
            default_value = "20",
            value_parser = parse_positive_usize,
            help = "Number of LSH bands (at least 1)"
        )]
        lsh_bands: usize,
        #[arg(
            long,
            help = "Minimum similarity to report (default: .kissconfig min_similarity)"
        )]
        min_similarity: Option<f64>,
        #[arg(long, value_name = "PREFIX", help = "Path prefix to exclude")]
        ignore: Vec<String>,
    },
    #[command(about = "Display all available rules and their current thresholds")]
    Rules,
    #[command(about = "Write a dependency graph")]
    Viz {
        #[arg(help = "Output file (.md, .mmd/.mermaid, .dot, or .txt)")]
        out: PathBuf,
        #[arg(
            default_value = ".",
            value_name = "PATH",
            help = "Files or directories to analyze"
        )]
        paths: Vec<String>,
        #[arg(
            long,
            value_name = "Z",
            help = "Fraction of modules to keep as graph nodes (0.0-1.0); default 1.0, except that .md output defaults to an automatically grouped summary"
        )]
        zoom: Option<f64>,
        #[arg(
            long,
            value_name = "N",
            conflicts_with = "zoom",
            help = "Target number of graph nodes; for .md output, the maximum number of groups in the summary"
        )]
        num_nodes: Option<usize>,
        #[arg(
            long,
            value_name = "N",
            conflicts_with = "zoom",
            help = "Group modules by the first N segments of their module path; .md output becomes an architecture summary"
        )]
        level: Option<usize>,
        #[arg(
            long,
            value_name = "GROUP",
            help = "Show only the modules under this module path (e.g. test_runner or ennbo.o1); .md output adds the group's boundary"
        )]
        focus: Option<String>,
        #[arg(long, value_name = "PREFIX", help = "Path prefix to exclude")]
        ignore: Vec<String>,
    },
    #[command(
        alias = "t",
        about = "Run tests and enforce time, test-count, and orphan gates"
    )]
    Test {
        #[arg(
            num_args = 0..,
            value_name = "TARGET",
            help = "commit, base, main, ., or PATH / PATH::symbol / directory. Bare kiss test is the whole repository."
        )]
        operands: Vec<String>,
        #[arg(long, value_name = "BRANCH", help = "Branch name for kiss test main")]
        main_branch: Option<String>,
        #[arg(long, value_name = "BRANCH", help = "Branch name for kiss test base")]
        base_branch: Option<String>,
        #[arg(
            short = 'j',
            long,
            value_name = "JOBS",
            value_parser = parse_positive_usize,
            help = "Maximum number of test jobs to run concurrently"
        )]
        jobs: Option<usize>,
    },
}

pub fn parse_positive_usize(s: &str) -> Result<usize, String> {
    let value = s
        .parse::<usize>()
        .map_err(|_| format!("expected a positive integer, got '{s}'"))?;
    if value == 0 {
        return Err("expected a positive integer, got '0'".to_string());
    }
    Ok(value)
}
