/// Building a document diagram from sample documents.
mod build;
/// Inferring collections from sample documents.
mod infer;
/// A JSON value that keeps the order of object keys.
mod json;
/// JSON Schema and MongoDB validator writers.
mod schema;
#[cfg(test)]
mod tests;

pub use build::diagram_from_json;
pub use infer::{collections_from_json, Sampled};
pub use schema::{json_schema, mongo_validators};
