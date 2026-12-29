/// The `lang!` macro for declaring language specifications.
///
/// Provides a compact syntax for defining `LanguageSpec` instances with
/// various combinations of line comments, block comments, string handling,
/// and shebang detection.
///
/// # Optional flags
///
/// - `nested: true` — enable nested block comment tracking (variants with
///   block comments)
/// - `sq: true` — treat single quotes as string delimiters
/// - `tq: true` — enable triple-quote string support (line-comment variant
///   only)
/// - `tqc: true` — count triple-quoted strings as comment (line-comment
///   variant only)
/// - `shebangs: [...]` — shebang interpreter names (variants with a single
///   line comment marker)
///
/// Every variant normalizes its comment syntax and forwards to the `@spec`
/// arm, which holds the single `LanguageSpec` literal.
///
/// Languages needing `line_comment_not_before`, `doc_attributes`, `pragma`
/// or `raw_strings` are written as `LanguageSpec` struct literals instead
/// (see Rust, Haskell and Kaikai).
macro_rules! lang_spec {
    ($name:expr, ext: [$($ext:expr),*], files: [$($f:expr),*], $($rest:tt)*) => {
        lang_spec!(@build $name, &[$($ext),*], &[$($f),*], $($rest)*)
    };
    ($name:expr, ext: [$($ext:expr),*], $($rest:tt)*) => {
        lang_spec!(@build $name, &[$($ext),*], &[], $($rest)*)
    };
    // line + block
    (@build $name:expr, $ext:expr, $files:expr,
     line: $lc:expr, block: $bo:expr, $bc:expr
     $(, nested: $nested:expr)?
     $(, sq: $sq:expr)?
     $(, shebangs: [$($sh:expr),*])?
    ) => {
        lang_spec!(@spec $name, $ext, $files, &[$lc], Some(($bo, $bc))
            $(, nested: $nested)? $(, sq: $sq)? $(, shebangs: [$($sh),*])?)
    };
    // line comment only
    (@build $name:expr, $ext:expr, $files:expr,
     line: $lc:expr
     $(, sq: $sq:expr)?
     $(, tq: $tq:expr)?
     $(, tqc: $tqc:expr)?
     $(, shebangs: [$($sh:expr),*])?
    ) => {
        lang_spec!(@spec $name, $ext, $files, &[$lc], None
            $(, sq: $sq)? $(, tq: $tq)?
            $(, shebangs: [$($sh),*])? $(, tqc: $tqc)?)
    };
    // block only (no line comment)
    (@build $name:expr, $ext:expr, $files:expr,
     block: $bo:expr, $bc:expr
     $(, nested: $nested:expr)?
     $(, sq: $sq:expr)?
    ) => {
        lang_spec!(@spec $name, $ext, $files, &[], Some(($bo, $bc))
            $(, nested: $nested)? $(, sq: $sq)?)
    };
    // multiple line comment markers (e.g. DOS Batch: :: and rem)
    (@build $name:expr, $ext:expr, $files:expr,
     lines: [$($lc:expr),+]
    ) => {
        lang_spec!(@spec $name, $ext, $files, &[$($lc),+], None)
    };
    // no comments
    (@build $name:expr, $ext:expr, $files:expr,
     none
    ) => {
        lang_spec!(@spec $name, $ext, $files, &[], None)
    };
    // The single LanguageSpec literal every variant expands to.
    (@spec $name:expr, $ext:expr, $files:expr, $lines:expr, $block:expr
     $(, nested: $nested:expr)?
     $(, sq: $sq:expr)?
     $(, tq: $tq:expr)?
     $(, shebangs: [$($sh:expr),*])?
     $(, tqc: $tqc:expr)?
    ) => {
        LanguageSpec {
            name: $name,
            extensions: $ext,
            filenames: $files,
            line_comments: $lines,
            block_comment: $block,
            nested_block_comments: false $(|| $nested)?,
            single_quote_strings: false $(|| $sq)?,
            triple_quote_strings: false $(|| $tq)?,
            triple_quote_comments: false $(|| $tqc)?,
            shebangs: &[$($($sh),*)?],
            ..LanguageSpec::PLAIN
        }
    };
}

pub(super) use lang_spec;
