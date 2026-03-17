; ─── ForgeScript injections ────────────────────────────────────────────────
; Injects JavaScript highlighting into the content of $djsEval[...]

(djseval_call
  (js_content) @content
  (#set! injection.language "javascript")
  (#set! injection.combined))
