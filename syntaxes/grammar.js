/**
 * tree-sitter-forge grammar
 *
 * ForgeScript syntax:
 *   - Functions:  $funcName  or  $funcName[arg1;arg2;...]
 *   - Modifiers:  !$func  @$func  #$func  ?$func  &$func  (prefix before $)
 *   - Arguments:  separated by ;
 *   - Nested:     $outer[$inner[a;b];c]
 *   - Comments:   // line   and  /* block *\/
 *   - Strings:    "..." and '...'
 *   - Numbers:    123  3.14
 *   - djsEval:    $djsEval[<js code>]  — JS embedded
 */

module.exports = grammar({
  name: "forge",

  extras: ($) => [/\s/],

  conflicts: ($) => [],

  rules: {
    // Root: a sequence of any top-level nodes
    source_file: ($) =>
      repeat(
        choice(
          $.line_comment,
          $.block_comment,
          $.djseval_call,
          $.function_call,
          $.string,
          $.number,
          $.text_content,
        ),
      ),

    // ── Comments ─────────────────────────────────────────────────────────

    line_comment: (_) => token(seq("//", /.*/)),

    block_comment: (_) =>
      token(seq("/*", /[^*]*\*+([^/*][^*]*\*+)*/, "/")),

    // ── $djsEval[...] — embedded JavaScript ──────────────────────────────

    djseval_call: ($) =>
      seq(
        optional($.modifier),
        "$",
        alias("djsEval", $.function_name),
        "[",
        optional($.js_content),
        "]",
      ),

    js_content: (_) =>
      // Everything up to (but not including) an unescaped ]
      // The injection query will mark this as embedded JS.
      token(repeat1(choice(/[^\]\\]/, /\\./)));,

    // ── Regular function call ─────────────────────────────────────────────

    function_call: ($) =>
      choice(
        // With arguments: $func[...]
        seq(
          optional($.modifier),
          "$",
          $.function_name,
          $.arguments,
        ),
        // Standalone: $func
        seq(
          optional($.modifier),
          "$",
          $.function_name,
        ),
      ),

    function_name: (_) => /[a-zA-Z_][a-zA-Z0-9_]*/,

    // Prefix modifiers: one or more of ! @ # ? &
    modifier: (_) => /[!@#?&]+/,

    // ── Arguments block [arg;arg;...] ─────────────────────────────────────

    arguments: ($) =>
      seq(
        "[",
        optional(
          seq(
            $.argument,
            repeat(seq($.argument_separator, $.argument)),
            optional($.argument_separator),
          ),
        ),
        "]",
      ),

    argument: ($) =>
      repeat1(
        choice(
          $.line_comment,
          $.block_comment,
          $.djseval_call,
          $.function_call,
          $.string,
          $.number,
          $.argument_text,
        ),
      ),

    // Text inside an argument (not a special token)
    argument_text: (_) => token(repeat1(choice(/[^\[\];"'$\/\\0-9]/, /\\./)));,

    argument_separator: (_) => ";",

    // ── Strings ───────────────────────────────────────────────────────────

    string: ($) =>
      choice($.double_quoted_string, $.single_quoted_string),

    double_quoted_string: ($) =>
      seq(
        '"',
        repeat(choice($.escape_sequence, /[^"\\]/)),
        '"',
      ),

    single_quoted_string: ($) =>
      seq(
        "'",
        repeat(choice($.escape_sequence, /[^'\\]/)),
        "'",
      ),

    escape_sequence: (_) => token(seq("\\", /./)),

    // ── Number ────────────────────────────────────────────────────────────

    number: (_) => /\b\d+(\.\d+)?\b/,

    // ── Plain text (anything outside a special construct) ─────────────────

    text_content: (_) =>
      token(repeat1(choice(/[^\[\]$;\/'"\\0-9\s]/, /\\./)));,
  },
});
