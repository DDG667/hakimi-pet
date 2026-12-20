use super::markdown::{parse_inline_markdown, parse_markdown_blocks, DialogBlock, MdSpanKind};

#[test]
fn inline_markdown_handles_styles_code_links_and_snake_case() {
    let spans = parse_inline_markdown(
        "Use `cargo test` with **bold**, *italic*, ~~old~~, [docs](https://example.com), and foo_bar_baz.",
    );
    assert!(spans
        .iter()
        .any(|s| s.kind == MdSpanKind::Code && s.text == "cargo test"));
    assert!(spans
        .iter()
        .any(|s| s.kind == MdSpanKind::Bold && s.text == "bold"));
    assert!(spans
        .iter()
        .any(|s| s.kind == MdSpanKind::Italic && s.text == "italic"));
    assert!(spans
        .iter()
        .any(|s| s.kind == MdSpanKind::Strike && s.text == "old"));
    assert!(spans
        .iter()
        .any(|s| s.kind == MdSpanKind::Link && s.text == "docs"));
    assert!(spans
        .iter()
        .any(|s| s.kind == MdSpanKind::Normal && s.text.contains("foo_bar_baz")));
}

#[test]
fn block_markdown_parses_headings_code_quotes_rules_and_lists() {
    let md = "## 原因\n\
缺少依赖。\n\n\
> 提示：**先备份**配置\n\n\
---\n\
- 主项\n  - 子项\n\
1. 第一步\n\n\
```bash\n\
cargo check --all-targets\n\
```";
    let blocks = parse_markdown_blocks(md);
    assert_eq!(
        blocks[0],
        DialogBlock::Heading {
            level: 2,
            text: "原因".to_string()
        }
    );
    assert_eq!(blocks[1], DialogBlock::Paragraph("缺少依赖。".to_string()));
    assert_eq!(
        blocks[2],
        DialogBlock::Blockquote("提示：**先备份**配置".to_string())
    );
    assert_eq!(blocks[3], DialogBlock::HorizontalRule);
    assert_eq!(
        blocks[4],
        DialogBlock::Bullet {
            marker: "•".to_string(),
            indent: 0,
            text: "主项".to_string()
        }
    );
    assert_eq!(
        blocks[5],
        DialogBlock::Bullet {
            marker: "•".to_string(),
            indent: 1,
            text: "子项".to_string()
        }
    );
    assert_eq!(
        blocks[6],
        DialogBlock::Bullet {
            marker: "1.".to_string(),
            indent: 0,
            text: "第一步".to_string()
        }
    );
    assert_eq!(
        blocks[7],
        DialogBlock::CodeBlock {
            lang: Some("bash".to_string()),
            code: "cargo check --all-targets".to_string()
        }
    );
}
