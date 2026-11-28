use std::collections::HashMap;
use std::path::PathBuf;

use tree_sitter::Node;

use crate::config::Config;
use crate::violation::Violation;

use super::dependency_graph::{DependencyGraph, ModuleGraphMetrics, is_crate_root_aggregator};
use super::top_level_cycles::{TopLevelCycle, top_level_cycles};

include!("analyze_body.rs");
