use std::rc::Rc;

use markdown::{Alignment, Block, BlockKind, Inline, InlineRun};
use slint::{ComponentHandle, ModelRc, SharedString, StyledText, VecModel};

use crate::{
    Markdown, MarkdownBlock, MarkdownBlockKind, MarkdownImageState, Viewport,
    image_loader::{ImageSyncLoad, image_load_sync, image_schedule},
};

pub fn setup(viewport: &Viewport) {
    viewport
        .global::<Markdown>()
        .on_render_markdown(render_markdown);
}

fn render_markdown(source: SharedString) -> ModelRc<MarkdownBlock> {
    let model = Rc::new(VecModel::from(blocks(source.as_str())));
    image_schedule(&model);
    ModelRc::from(model)
}

fn blocks(source: &str) -> Vec<MarkdownBlock> {
    markdown::parse(source)
        .blocks
        .into_iter()
        .map(map_block)
        .collect()
}

fn model_rc<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

fn map_block(block: Block) -> MarkdownBlock {
    let mut mapped = MarkdownBlock {
        quote_depth: i32::from(block.quote_depth),
        list_depth: i32::from(block.list_depth),
        list_checked: -1,
        ..Default::default()
    };

    match block.kind {
        BlockKind::Paragraph(inline) => {
            mapped.kind = MarkdownBlockKind::Paragraph;
            mapped.text = styled_text(&inline);
        }
        BlockKind::Heading { level, mut text } => {
            for run in &mut text.runs {
                run.bold = true;
            }
            mapped.kind = MarkdownBlockKind::Heading;
            mapped.level = i32::from(level);
            mapped.text = styled_text(&text);
        }
        BlockKind::ListItem {
            ordered,
            index,
            checked,
            text,
        } => {
            mapped.kind = MarkdownBlockKind::ListItem;
            mapped.list_ordered = ordered;
            mapped.list_index = i32::try_from(index).unwrap_or(i32::MAX);
            mapped.list_checked = match checked {
                Some(true) => 1,
                Some(false) => 0,
                None => -1,
            };
            mapped.text = styled_text(&text);
        }
        BlockKind::Code { language, code } => {
            mapped.kind = MarkdownBlockKind::Code;
            mapped.language = language.into();
            mapped.code = code.into();
        }
        BlockKind::Table {
            aligns,
            header,
            rows,
        } => {
            mapped.kind = MarkdownBlockKind::Table;
            mapped.aligns = model_rc(aligns.into_iter().map(alignment).collect());
            mapped.header = model_rc(header.iter().map(styled_text).collect());
            mapped.rows = model_rc(
                rows.iter()
                    .map(|row| model_rc(row.iter().map(styled_text).collect()))
                    .collect(),
            );
        }
        BlockKind::Divider => {
            mapped.kind = MarkdownBlockKind::Divider;
        }
        BlockKind::Image { alt, source } => {
            mapped.kind = MarkdownBlockKind::Image;
            mapped.alt = alt.into();
            mapped.image_source = source.as_str().into();
            match image_load_sync(&source) {
                ImageSyncLoad::Remote => {
                    mapped.image_state = MarkdownImageState::Loading;
                }
                ImageSyncLoad::Done(Ok(image)) => {
                    mapped.image = image;
                    mapped.image_state = MarkdownImageState::Ready;
                }
                ImageSyncLoad::Done(Err(err)) => {
                    log::debug!("{}", err);
                    mapped.image_state = MarkdownImageState::Failed;
                }
            }
        }
        BlockKind::RawText(text) => {
            mapped.kind = MarkdownBlockKind::RawText;
            mapped.text = StyledText::from_plain_text(&text);
        }
    }

    mapped
}

fn styled_text(inline: &Inline) -> StyledText {
    let has_styles = inline
        .runs
        .iter()
        .any(|run| run.bold || run.italic || run.strike || run.code || run.link.is_some());

    if !has_styles {
        return StyledText::from_plain_text(&inline.plain_text());
    }

    match StyledText::from_markdown(&inline_markup(inline)) {
        Ok(styled) => styled,
        Err(_) => StyledText::from_plain_text(&inline.plain_text()),
    }
}

fn inline_markup(inline: &Inline) -> String {
    let mut merged: Vec<InlineRun> = Vec::new();

    for run in &inline.runs {
        if run.text.is_empty() {
            continue;
        }
        if let Some(last) = merged.last_mut()
            && same_style(last, run)
        {
            last.text.push_str(&run.text);
            continue;
        }
        merged.push(run.clone());
    }

    merged.iter().map(run_markup).collect()
}

fn same_style(left: &InlineRun, right: &InlineRun) -> bool {
    left.bold == right.bold
        && left.italic == right.italic
        && left.strike == right.strike
        && left.code == right.code
        && left.link == right.link
}

fn run_markup(run: &InlineRun) -> String {
    if run.text.is_empty() {
        return String::new();
    }

    if run.code {
        let mut text = wrap_run_styles(code_markup(&run.text), run);
        if let Some(link) = &run.link {
            text = format!("[{}]({})", text, link_destination(link));
        }
        return text;
    }

    let leading_len = run.text.len() - run.text.trim_start().len();
    let trailing_len = run.text.len() - run.text.trim_end().len();
    let leading = &run.text[..leading_len];
    let core_end = run.text.len() - trailing_len;
    let trailing = &run.text[core_end..];

    if leading_len == run.text.len() {
        return escape_markdown(&run.text);
    }

    let mut text = wrap_run_styles(escape_markdown(&run.text[leading_len..core_end]), run);
    if let Some(link) = &run.link {
        text = format!("[{}]({})", text, link_destination(link));
    }

    format!(
        "{}{}{}",
        escape_markdown(leading),
        text,
        escape_markdown(trailing)
    )
}

fn wrap_run_styles(text: String, run: &InlineRun) -> String {
    let mut text = text;
    if run.strike {
        text = format!("~~{}~~", text);
    }
    if run.italic {
        text = format!("*{}*", text);
    }
    if run.bold {
        text = format!("**{}**", text);
    }
    text
}

fn escape_markdown(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if character == '\n' {
            escaped.push('\n');
        } else if character.is_ascii_punctuation() {
            escaped.push('\\');
            escaped.push(character);
        } else {
            escaped.push(character);
        }
    }
    escaped
}

fn code_markup(text: &str) -> String {
    let fence = "`".repeat(longest_backtick_run(text) + 1);
    if text.starts_with('`')
        || text.ends_with('`')
        || (text.starts_with(' ') && text.ends_with(' '))
    {
        format!("{} {} {}", fence, text, fence)
    } else {
        format!("{}{}{}", fence, text, fence)
    }
}

fn longest_backtick_run(text: &str) -> usize {
    let mut longest = 0;
    let mut current = 0;
    for character in text.chars() {
        if character == '`' {
            current += 1;
            longest = longest.max(current);
        } else {
            current = 0;
        }
    }
    longest
}

fn link_destination(url: &str) -> String {
    let url = url.replace('\\', "\\\\");
    if url
        .chars()
        .any(|character| character.is_whitespace() || character == '(' || character == ')')
    {
        format!("<{}>", url.replace('<', "%3C").replace('>', "%3E"))
    } else {
        url
    }
}

fn alignment(value: Alignment) -> i32 {
    match value {
        Alignment::None | Alignment::Left => 0,
        Alignment::Center => 1,
        Alignment::Right => 2,
    }
}
