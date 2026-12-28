use comrak::nodes::{AstNode, ListType, NodeValue, TableAlignment};
use comrak::{Arena, Options, parse_document};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Document {
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    pub quote_depth: u8,
    pub list_depth: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph(Inline),
    Heading {
        level: u8,
        text: Inline,
    },
    ListItem {
        ordered: bool,
        index: u64,
        checked: Option<bool>,
        text: Inline,
    },
    Code {
        language: String,
        code: String,
    },
    Table {
        aligns: Vec<Alignment>,
        header: Vec<Inline>,
        rows: Vec<Vec<Inline>>,
    },
    Divider,
    Image {
        alt: String,
        source: String,
    },
    RawText(String),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Alignment {
    #[default]
    None,
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inline {
    pub runs: Vec<InlineRun>,
}

impl Inline {
    pub fn plain_text(&self) -> String {
        self.runs.iter().map(|run| run.text.as_str()).collect()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InlineRun {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub link: Option<String>,
}

pub fn parse(source: &str) -> Document {
    let arena = Arena::new();
    let mut options = Options::default();
    options.extension.table = true;
    options.extension.strikethrough = true;
    options.extension.tasklist = true;
    options.extension.autolink = true;

    let root = parse_document(&arena, source, &options);
    let mut blocks = Vec::new();
    visit_children(root, &mut blocks, Context::default());
    Document { blocks }
}

#[derive(Clone, Copy, Default)]
struct Context {
    quote_depth: u8,
    list_depth: u8,
}

impl Context {
    fn quoted(self) -> Self {
        Self {
            quote_depth: self.quote_depth.saturating_add(1),
            ..self
        }
    }

    fn listed(self) -> Self {
        Self {
            list_depth: self.list_depth.saturating_add(1),
            ..self
        }
    }
}

fn push_block(blocks: &mut Vec<Block>, kind: BlockKind, context: Context) {
    blocks.push(Block {
        kind,
        quote_depth: context.quote_depth,
        list_depth: context.list_depth,
    });
}

fn visit_children<'a>(node: &'a AstNode<'a>, blocks: &mut Vec<Block>, context: Context) {
    for child in node.children() {
        visit_block(child, blocks, context);
    }
}

fn visit_block<'a>(node: &'a AstNode<'a>, blocks: &mut Vec<Block>, context: Context) {
    let value = node.data.borrow().value.clone();
    match value {
        NodeValue::Document => visit_children(node, blocks, context),
        NodeValue::BlockQuote | NodeValue::MultilineBlockQuote(_) => {
            visit_children(node, blocks, context.quoted());
        }
        NodeValue::List(list) => {
            let ordered = matches!(list.list_type, ListType::Ordered);
            let mut index = if ordered { list.start as u64 } else { 0 };

            for child in node.children() {
                let value = child.data.borrow().value.clone();
                let checked = match value {
                    NodeValue::Item(_) => None,
                    NodeValue::TaskItem(task) => Some(task.symbol.is_some()),
                    _ => continue,
                };

                visit_item(child, blocks, context, ordered, index, checked);

                if ordered {
                    index = index.saturating_add(1);
                }
            }
        }
        NodeValue::Item(_) => visit_item(node, blocks, context, false, 0, None),
        NodeValue::TaskItem(task) => {
            visit_item(node, blocks, context, false, 0, Some(task.symbol.is_some()));
        }
        NodeValue::Paragraph => {
            let mut inline = Inline::default();

            for child in node.children() {
                let value = child.data.borrow().value.clone();
                if let NodeValue::Image(link) = value {
                    if !inline.runs.is_empty() {
                        push_block(
                            blocks,
                            BlockKind::Paragraph(std::mem::take(&mut inline)),
                            context,
                        );
                    }
                    push_block(
                        blocks,
                        BlockKind::Image {
                            alt: image_alt(child),
                            source: link.url.clone(),
                        },
                        context,
                    );
                } else {
                    collect_inline(child, Style::default(), &mut inline);
                }
            }

            if !inline.runs.is_empty() {
                push_block(blocks, BlockKind::Paragraph(inline), context);
            }
        }
        NodeValue::Heading(heading) => {
            let text = inline_from_children(node, Style::default());
            push_block(
                blocks,
                BlockKind::Heading {
                    level: heading.level,
                    text,
                },
                context,
            );
        }
        NodeValue::CodeBlock(code) => {
            let language = code
                .info
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_string();
            let literal = code.literal.trim_end_matches('\n').to_string();
            push_block(
                blocks,
                BlockKind::Code {
                    language,
                    code: literal,
                },
                context,
            );
        }
        NodeValue::HtmlBlock(html) => {
            let literal = html.literal.trim_end_matches('\n').to_string();
            if !literal.is_empty() {
                push_block(blocks, BlockKind::RawText(literal), context);
            }
        }
        NodeValue::ThematicBreak(_) => push_block(blocks, BlockKind::Divider, context),
        NodeValue::Table(table) => {
            let aligns: Vec<Alignment> = table
                .alignments
                .iter()
                .map(|alignment| match alignment {
                    TableAlignment::None => Alignment::None,
                    TableAlignment::Left => Alignment::Left,
                    TableAlignment::Center => Alignment::Center,
                    TableAlignment::Right => Alignment::Right,
                })
                .collect();
            let column_count = aligns.len();

            let mut header = Vec::new();
            let mut rows = Vec::new();

            for row in node.children() {
                let is_header = match row.data.borrow().value.clone() {
                    NodeValue::TableRow(row) => row.header,
                    _ => false,
                };

                let mut cells = Vec::new();
                for cell in row.children() {
                    cells.push(inline_from_children(cell, Style::default()));
                }
                while cells.len() < column_count {
                    cells.push(Inline::default());
                }
                cells.truncate(column_count);

                if is_header && header.is_empty() {
                    header = cells;
                } else {
                    rows.push(cells);
                }
            }

            push_block(
                blocks,
                BlockKind::Table {
                    aligns,
                    header,
                    rows,
                },
                context,
            );
        }
        NodeValue::Raw(text) => push_block(blocks, BlockKind::RawText(text), context),
        _ => {}
    }
}

fn visit_item<'a>(
    node: &'a AstNode<'a>,
    blocks: &mut Vec<Block>,
    context: Context,
    ordered: bool,
    index: u64,
    checked: Option<bool>,
) {
    let mut children = node.children().peekable();
    let mut leading = Inline::default();
    let mut first_block = None;

    for child in children.by_ref() {
        let value = child.data.borrow().value.clone();
        match value {
            NodeValue::Paragraph => {
                leading = inline_from_children(child, Style::default());
                break;
            }
            value if value.contains_inlines() => {
                collect_inline(child, Style::default(), &mut leading);
            }
            _ => {
                first_block = Some(child);
                break;
            }
        }
    }

    push_block(
        blocks,
        BlockKind::ListItem {
            ordered,
            index,
            checked,
            text: leading,
        },
        context,
    );

    let content_context = context.listed();
    if let Some(child) = first_block {
        visit_block(child, blocks, content_context);
    }
    for child in children {
        visit_block(child, blocks, content_context);
    }
}

#[derive(Clone, Default)]
struct Style {
    bold: bool,
    italic: bool,
    strike: bool,
    code: bool,
    link: Option<String>,
}

fn inline_from_children<'a>(node: &'a AstNode<'a>, style: Style) -> Inline {
    let mut inline = Inline::default();
    for child in node.children() {
        collect_inline(child, style.clone(), &mut inline);
    }
    inline
}

fn collect_inline<'a>(node: &'a AstNode<'a>, style: Style, inline: &mut Inline) {
    let value = node.data.borrow().value.clone();
    match value {
        NodeValue::Text(text) => push_run(inline, text.into_owned(), style),
        NodeValue::Code(code) => {
            let mut style = style;
            style.code = true;
            push_run(inline, code.literal, style);
        }
        NodeValue::SoftBreak | NodeValue::LineBreak => push_run(inline, "\n".to_string(), style),
        NodeValue::HtmlInline(text) | NodeValue::Raw(text) => push_run(inline, text, style),
        NodeValue::Emph(_) => {
            let mut style = style;
            style.italic = true;
            for child in node.children() {
                collect_inline(child, style.clone(), inline);
            }
        }
        NodeValue::Strong(_) => {
            let mut style = style;
            style.bold = true;
            for child in node.children() {
                collect_inline(child, style.clone(), inline);
            }
        }
        NodeValue::Strikethrough(_) => {
            let mut style = style;
            style.strike = true;
            for child in node.children() {
                collect_inline(child, style.clone(), inline);
            }
        }
        NodeValue::Link(link) => {
            let mut style = style;
            style.link = Some(link.url.clone());
            for child in node.children() {
                collect_inline(child, style.clone(), inline);
            }
        }
        NodeValue::Image(link) => {
            let alt = image_alt(node);
            let text = if alt.is_empty() {
                link.url.clone()
            } else {
                alt
            };
            push_run(inline, text, style);
        }
        _ => {}
    }
}

fn push_run(inline: &mut Inline, text: String, style: Style) {
    if text.is_empty() {
        return;
    }
    inline.runs.push(InlineRun {
        text,
        bold: style.bold,
        italic: style.italic,
        strike: style.strike,
        code: style.code,
        link: style.link,
    });
}

fn image_alt<'a>(node: &'a AstNode<'a>) -> String {
    let mut inline = Inline::default();
    for child in node.children() {
        collect_inline(child, Style::default(), &mut inline);
    }
    inline.plain_text()
}
