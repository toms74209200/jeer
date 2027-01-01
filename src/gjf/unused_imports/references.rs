use super::super::javadoc::markdown::{Inline, Label, inlines, texts};
use super::doc_comment_parser::{Members, Signature, split};

enum Target {
    Definition,
    Element(Signature),
}

pub(super) fn references(markdown: &str) -> Vec<String> {
    let comment = markdown.replace('\0', "\u{fffd}");
    let (contents, definitions) = texts(&comment);
    let reference = |label: &str| {
        let label = label.replace(r"\[\]", "[]");
        match definitions.contains(&Label::from(label.as_str())) {
            true => Some(Target::Definition),
            false => {
                let signature: Vec<u16> = label.encode_utf16().collect();
                split(&signature, Members::Optional)
                    .ok()
                    .map(Target::Element)
            }
        }
    };
    contents
        .into_iter()
        .flat_map(|content| {
            inlines(&content, reference)
                .into_iter()
                .filter_map(|inline| match inline {
                    Inline::Reference(Target::Element(signature)) => Some(signature),
                    Inline::Reference(Target::Definition) | Inline::CodeSpan { .. } => None,
                })
                .flatten()
                .collect::<Vec<String>>()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::references;

    #[test]
    fn when_references_with_a_markdown_text_then_returns_the_names_of_its_links() {
        let cases: [(&str, &[&str]); 36] = [
            (
                " See [Doc] and [text][Other] but not `[Code]` or \\[1].",
                &["Doc", "Other"],
            ),
            (" [B](https://example.com)", &[]),
            (" [B", &[]),
            (" \u{fffc} and [C]", &["C"]),
            (" [B()]", &[]),
            (" [#a(@B int)] [C]", &["C"]),
            (" [x][#a(@B int)]", &[]),
            (" [B c]", &[]),
            (" [B#f(C d, E<F>)]", &["B", "C", "E", "F"]),
            (r" [B#f(C\[\])]", &["B", "C"]),
            (" [B#f(C[])]", &[]),
            (" [m/B]", &["B"]),
            (" [B][]", &["B"]),
            (" [B][C[]]", &["B"]),
            (" [1][B]", &["B"]),
            (" [B][C d]", &[]),
            (" [B#f(C,\n   D)]", &["B", "C", "D"]),
            (" > [B#f(C,\n > D)]", &["B", "C", "D"]),
            (" [m/#f]", &[]),
            (" a\n   [B]", &["B"]),
            (" [B\0] [C] [D\0][] [x][E\0]", &["C"]),
            (" [B#f(C,\n > D)]", &[]),
            (" [B#f(C,\n\n D)]", &[]),
            (" # [B#f(C,\n D)]", &[]),
            (" [B#f(C,\n - D)]", &[]),
            (" - [B#f(C,\n D)]", &["B", "C", "D"]),
            (" [B#f(C,\n     > D)]", &[]),
            (" a\n\n >  [B] [C]\n - b [D]", &["B", "C", "D"]),
            (" a\n\n     [B]\n\n [C]", &["C"]),
            (" `a\n\n b` [B]", &["B"]),
            (" a\n\n     `\n\n b` [B]", &["B"]),
            (" \u{e9}`\u{e9}`\n\n \u{e9} [B]\n \u{e9} [C]", &["B", "C"]),
            (" a\\\n [B]", &["B"]),
            (r" \[B] [C]", &["C"]),
            (" a | b\n ---|---\n [B] | [C]", &["B", "C"]),
            (" a | b\n ---|---\n c | [B#f(C,\n D)] | d", &[]),
        ];
        for (markdown, expected) in cases {
            let names = references(markdown);

            assert_eq!(names, expected, "{markdown:?}");
        }
    }

    #[test]
    fn when_references_with_escapes_code_autolinks_or_raw_html_then_returns_the_names_of_the_links_outside_them()
     {
        let cases: [(&str, &[&str]); 45] = [
            (r" \\[B]", &["B"]),
            (r" \[B]", &[]),
            (r" \a[B]", &["B"]),
            (r" \é[B]", &["B"]),
            (r" \`[B]`", &["B"]),
            (r" `a\` [B]`", &["B"]),
            (r" \<a b='[B]'>", &["B"]),
            (r" \![B]", &["B"]),
            (r" !\[B]", &[]),
            (" `x [B]", &["B"]),
            (" `a [B]` [C]", &["C"]),
            (" ``a ` [B] ``` b`` [C]", &["C"]),
            (" ``a ` [B] ``` b` [C]", &["C"]),
            (" ``[B] `[C]", &["B", "C"]),
            (" `a\n[B]` [C]", &["C"]),
            (" a `\n\n [B]", &["B"]),
            (" # a `\n [B] `", &["B"]),
            (" - a `\n - [B] `", &["B"]),
            (" a `\n ***\n [B] `", &["B"]),
            (" <http://x[B]>", &[]),
            (" <http://x [B]>", &["B"]),
            (" <h:[B]>", &["B"]),
            (" <x@b> [B]", &["B"]),
            (" x <a href=\"[B]\">", &[]),
            (" x <a href='[B]'/>", &[]),
            (" x <a href=[B]>", &[]),
            (" x <a\n b='[B]'\n c>", &[]),
            (" x <a [B]>", &["B"]),
            (" x <a href=\"[B]>", &["B"]),
            (" x </a [B]>", &["B"]),
            (" x </a > [B]", &["B"]),
            (" x <!-- [B] -->", &[]),
            (" x <!--> [B] -->", &["B"]),
            (" x <!-- [B]", &["B"]),
            (" x <? [B] ?>", &[]),
            (" x <?? [B] ?>", &["B"]),
            (" x <!X [B]>", &[]),
            (" x <!X[B]>", &["B"]),
            (" x <![CDATA[[B]]]>", &[]),
            (" x <![CDATA [B]]>", &["B"]),
            (" x < [B]", &["B"]),
            (" [a `]` [B]](x)", &["B"]),
            (" [a <b c=']'>][B]", &["B"]),
            (" [B#f(`C`)]", &[]),
            (" [x](<a `b>) [B]`", &["B"]),
        ];
        for (markdown, expected) in cases {
            let names = references(markdown);

            assert_eq!(names, expected, "{markdown:?}");
        }
    }

    #[test]
    fn when_references_with_a_table_then_returns_the_names_of_the_links_in_each_cell_of_its_columns()
     {
        let cases: [(&str, &[&str]); 13] = [
            (" | ` | [B] ` |\n |---|---|", &["B"]),
            (" | a | b |\n |---|---|\n | ` | [B] ` |", &["B"]),
            (" | ` | [B] ` |\n |---|", &[]),
            (" | a | b |\n |---|---|\n | ![x | ][B] |", &["B"]),
            (" | a | b |\n |---|---|\n | [x | ]([B]) |", &["B"]),
            (" | a | b |\n |---|---|\n | <a b=\" | [B]\"> |", &["B"]),
            (" | a | b |\n |---|---|\n | <!-- | [B] --> |", &["B"]),
            (" | a | b |\n |---|---|\n | [x](y | [B]) |", &["x", "B"]),
            (" | a | b |\n |---|---|\n | [x][C | [B] |", &["x", "B"]),
            (" | a |\n |---|\n | x | [B] |", &[]),
            (" | a |\n |---|\n | [x\\|y][B] |", &["B"]),
            (" | a |\n |---|\n | `[x\\|` [B] |", &["B"]),
            (" | a |\n |---|\n [B] | [C]", &["B"]),
        ];
        for (markdown, expected) in cases {
            let names = references(markdown);

            assert_eq!(names, expected, "{markdown:?}");
        }
    }

    #[test]
    fn when_references_with_brackets_then_returns_the_names_of_the_links_commonmark_makes_of_them()
    {
        let cases: [(&str, &[&str]); 49] = [
            (" [B](x y)", &["B"]),
            (" [B](", &["B"]),
            (" [B](\n", &["B"]),
            (" [B](x(y)", &["B"]),
            (" [B](x(y))", &[]),
            (" [B]()", &[]),
            (" [B]( x )", &[]),
            (" [B](x\n y)", &["B"]),
            (" [B](x \"y\")", &[]),
            (" [B](x\n 'y')", &[]),
            (" [B](x (y))", &[]),
            (" [B](x (y(z)))", &["B"]),
            (" [B](x \"y\" z)", &["B"]),
            (" [B](x \"y)", &["B"]),
            (" [B](<x y>)", &[]),
            (" [B](<x y>\"z\")", &["B"]),
            (" [B](x y)[C]", &["B", "C"]),
            (" [B](x)[C]", &["C"]),
            (" ![B]", &[]),
            (" ![x][B]", &[]),
            (" ![][B]", &[]),
            (" ![B][]", &[]),
            (" ![B c][D]", &[]),
            (" ![B](x) [C]", &["C"]),
            (" ! [B]", &["B"]),
            (" [x]([B])", &[]),
            (" ![[B]](x)", &["B"]),
            (" [[B]](x)", &["B"]),
            (" [[B]][C]", &["B", "C"]),
            (" [[B c]][D]", &["D"]),
            (" [x ![y](z)][B]", &["B"]),
            (" [x ![C]][B]", &["B"]),
            (" [x](y [B])", &["x", "B"]),
            (" [a [B] c]", &["B"]),
            (" [B#f(C[])][] [D]", &["D"]),
            (" [[x](y) [B]](z) [C]", &["B", "C"]),
            (" [[x](y) ![z]](u) [B](v)", &[]),
            (" ![[x](y) [B]](z)", &["B"]),
            (" [![[x](y)]](z) [B]", &["B"]),
            (" [a ![[B]](x)][C]", &["B", "C"]),
            (" ] [B]", &["B"]),
            (" [a]] [B]", &["a", "B"]),
            (" [x]([B]", &["x", "B"]),
            (r" [B\]]", &[]),
            (r" [B][C\]]", &[]),
            (r" [x][C\] [B]", &["x", "B"]),
            (" [1][] [B]", &["B"]),
            (" [B][Cx", &["B"]),
            (" [B][](<`>) [C]`", &["B"]),
        ];
        for (markdown, expected) in cases {
            let names = references(markdown);

            assert_eq!(names, expected, "{markdown:?}");
        }
    }

    #[test]
    fn when_references_with_a_second_label_at_the_length_limit_then_returns_the_names_of_the_label_commonmark_reads()
     {
        let cases: [(char, usize, &[&str]); 4] = [
            ('a', 991, &["B", "C"]),
            ('\u{e9}', 991, &["B", "C"]),
            ('a', 992, &["x", "B", "C"]),
            ('\u{10400}', 991, &["x", "B", "C"]),
        ];
        for (first, more, expected) in cases {
            let label = format!("B#f(C {first}{})", "a".repeat(more));
            let markdown = format!(" [x][{label}]");

            let names = references(&markdown);

            assert_eq!(names, expected, "{first:?} {more}");
        }
    }

    #[test]
    fn when_references_with_link_reference_definitions_then_returns_the_names_of_the_other_links() {
        let cases: [(&str, &[&str]); 30] = [
            (" [B]: x\n\n [B] [C]", &["C"]),
            (" [B] [C]\n\n [B]: x", &["C"]),
            (" [b]: x\n\n [B]", &[]),
            (" [ B ]: x\n\n [B]", &[]),
            (" [B]: x\n\n [y][B]", &[]),
            (" [B]: x\n\n [B][]", &[]),
            (" [B]: x\n\n [B][C]", &["C"]),
            (" [B]: x\n\n [B][D e]", &[]),
            (" > [B]: x\n\n [B]", &[]),
            (" - [B]: x\n\n [B]", &[]),
            (" [B]\n\n - > [B]: x", &[]),
            (" [B]: x\n ===\n [B]", &[]),
            (" [B]: x\n\n | a |\n |---|\n | [B] |", &[]),
            (" [B#f(C)]: x\n\n [B#f(C)]", &[]),
            (" [B#f(C)]: x\n\n [B#f( C )]", &["B", "C"]),
            (" [B#f(C, D)]: x\n\n [B#f(C,\n D)]", &[]),
            (" [B#f(C\\[\\])]: x\n\n [B#f(C\\[\\])]", &["B", "C"]),
            (" [B]: x y\n\n [C]", &["B", "C"]),
            (" a\n [B]: x", &["B"]),
            (" [C]: x\n [B]", &["B"]),
            (" [x y]: u\n\n ![x y][B]", &[]),
            (" [x y]: u\n\n [x y][B]", &["B"]),
            (" [x y]: u\n\n [x [y] z][x y] [B]", &["y", "B"]),
            (" [x y]: u\n\n [[x y]]([B])", &["B"]),
            (" [x y]: u\n\n [[x y][]]([B])", &["B"]),
            (" [x y]: u\n\n ![[x y]]([B])", &[]),
            (" [x y]: u\n\n [![x y]]([B])", &[]),
            (" [x y]: u\n\n ![[B]][x y]", &["B"]),
            (" a `\n\n [B]: x\n\n [B]", &[]),
            (" [B]: x\n\n | ` | [B] ` |\n |---|---|", &[]),
        ];
        for (markdown, expected) in cases {
            let names = references(markdown);

            assert_eq!(names, expected, "{markdown:?}");
        }
    }
}
