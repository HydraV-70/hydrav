if exists("b:current_syntax") | finish | endif
syn match hvComment "//.*$"
syn match hvNumber "numb(\s*-\?[0-9.]\+\s*)"
syn region hvString start="text(" end=")"
syn keyword hvBool tru fal nul
syn match hvVar "let(\s*\w\+\s*)"
syn keyword hvCtrl contained nextgroup=NONE
syn match hvKeyword "\<\%(show\|ask\|use\|call\|make\|set\|fail\|stop\|skip\|try\|catch\)\>"
syn match hvCond "\<\%(if so\|if not\|if not so\|end if\|repeat with\|repeat\|end repeat\|conloop\|end conloop\|end make\|end try\|give back\)\>"
syn match hvOp "\<\%(plus\|minus\|multiply\|divided by\|remainder of\|joined with\|is equal to\|is not equal to\|is bigger than\|is smaller than\|is at least\|is at most\|and also\|or else\|not\)\>"
hi def link hvComment Comment
hi def link hvNumber Number
hi def link hvString String
hi def link hvBool Boolean
hi def link hvVar Identifier
hi def link hvKeyword Keyword
hi def link hvCond Conditional
hi def link hvOp Operator
let b:current_syntax = "hydrav"