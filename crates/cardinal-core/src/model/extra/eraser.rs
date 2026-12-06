//! Extras that keep what Eraser's diagram-as-code text says and the model cannot hold, shared by the reader and
//! the writer so a round trip loses nothing.

/// Element extra: the element's name in the text, when it differs from its label.
pub const NAME: &str = "eraser.name";
/// Element extra: the `icon` property as written, such as `aws-ec2`.
pub const ICON: &str = "eraser.icon";
/// Element or line extra: the `color` property as written, such as `blue`.
pub const COLOR: &str = "eraser.color";
/// Flowchart node extra: the `shape` property as written, when the model has no shape that draws it.
pub const SHAPE: &str = "eraser.shape";
/// Element or line extra: the properties the model does not hold (`colorMode`, `link`, `wrap`...), as written.
pub const PROPS: &str = "eraser.props";
/// Sequence fragment extra: the properties of each `else` or `and` block other than its label, one line per block.
pub const SECTION_PROPS: &str = "eraser.section_props";
/// Relationship line extra: `true` when the relationship was written from the referenced table, with `<`.
pub const REVERSED: &str = "eraser.reversed";
/// Relationship line extra without a foreign key: the two columns it joins, as `from to`.
pub const COLUMNS: &str = "eraser.columns";
/// Diagram extra: the `direction` statement's value.
pub const DIRECTION: &str = "eraser.direction";
/// Diagram extra: statements kept as written because the model has nothing to hold them, one per line.
pub const STATEMENTS: &str = "eraser.statements";
/// Diagram extra: the `legend` block, as written.
pub const LEGEND: &str = "eraser.legend";
