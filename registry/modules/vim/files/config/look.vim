scriptencoding utf-8
" ============================================================
" Visual escolhido no Hiraku Setup Manager (Vim → Personalizar):
" cores por cima do tema (Criador de tema), cursor, margem, abas,
" árvore de arquivos, pedaços da barra de status e layouts.
" Reaplicado sozinho quando o app grava o hiraku.json.
" ============================================================

" ---------------------------------------------------------------- Criador de tema
let s:fg = {
      \ 'fg': ['Normal'],
      \ 'comment': ['Comment'],
      \ 'string': ['String', 'Character'],
      \ 'function': ['Function'],
      \ 'type': ['Type', 'Structure', 'StorageClass', 'Typedef'],
      \ 'keyword': ['Keyword', 'Statement', 'Conditional', 'Repeat', 'Label', 'Exception'],
      \ 'operator': ['Operator'],
      \ 'number': ['Number', 'Float', 'Boolean', 'Constant'],
      \ 'linenr': ['LineNr'],
      \ 'linenr_current': ['CursorLineNr'],
      \ 'error': ['ErrorMsg', 'CocErrorSign', 'CocErrorVirtualText'],
      \ 'warn': ['WarningMsg', 'CocWarningSign', 'CocWarningVirtualText'],
      \ 'info': ['CocInfoSign', 'CocHintSign', 'CocInfoVirtualText'],
      \ 'border': ['VertSplit', 'CocFloatBorder'],
      \ }
let s:bg = {
      \ 'bg': ['Normal', 'SignColumn', 'EndOfBuffer', 'FoldColumn'],
      \ 'statusline': ['StatusLine', 'StatusLineNC'],
      \ 'tabline': ['TabLine', 'TabLineFill'],
      \ 'cursorline': ['CursorLine', 'CursorColumn'],
      \ 'visual': ['Visual'],
      \ 'search': ['Search', 'IncSearch', 'CurSearch'],
      \ 'popup': ['Pmenu', 'CocFloating'],
      \ }

function! s:Color(key) abort
    let l:v = HirakuGet('color_' . a:key, '')
    return type(l:v) == v:t_string && l:v =~# '^#\x\{6}$' ? l:v : ''
endfunction

" Um grupo ligado (hi link) a outro perde a ligação ao ganhar cor própria; por
" isso a cor vai com `hi!` e o resto do que o tema define (negrito...) fica.
function! s:Paint(group, attr, color) abort
    if !hlexists(a:group)
        return
    endif
    execute 'silent! hi ' . a:group . ' ' . a:attr . '=' . a:color
endfunction

function! s:Colors() abort
    for [l:k, l:groups] in items(s:fg)
        let l:c = s:Color(l:k)
        if l:c !=# ''
            for l:g in l:groups | call s:Paint(l:g, 'guifg', l:c) | endfor
        endif
    endfor
    for [l:k, l:groups] in items(s:bg)
        let l:c = s:Color(l:k)
        if l:c !=# ''
            for l:g in l:groups | call s:Paint(l:g, 'guibg', l:c) | endfor
        endif
    endfor
    for [l:k, l:g] in items({'error': 'CocErrorHighlight', 'warn': 'CocWarningHighlight', 'info': 'CocInfoHighlight'})
        let l:c = s:Color(l:k)
        if l:c !=# '' | call s:Paint(l:g, 'guisp', l:c) | endif
    endfor
endfunction

" ---------------------------------------------------------------- cursor
" Códigos do terminal (DECSCUSR): 2 bloco, 4 sublinhado, 6 barra; menos 1 = piscando.
let s:shapes = {'moderno': [2, 6, 4], 'bloco': [2, 2, 2], 'barra': [6, 6, 6], 'sublinhado': [4, 4, 4]}
if !exists('s:t_ti')
    let s:t_ti = &t_ti
endif

function! s:Cursor() abort
    let [l:n, l:i, l:r] = get(s:shapes, HirakuGet('cursor_shape', 'moderno'), s:shapes.moderno)
    if HirakuGet('cursor_blink', v:false)
        let [l:n, l:i, l:r] = [l:n - 1, l:i - 1, l:r - 1]
    endif
    let &t_EI = "\e[" . l:n . ' q'
    let &t_SI = "\e[" . l:i . ' q'
    let &t_SR = "\e[" . l:r . ' q'
    " ao abrir já no formato certo (o t_EI só vai ao sair do insert)
    let &t_ti = s:t_ti . "\e[" . l:n . ' q'
endfunction

" ---------------------------------------------------------------- número por modo
let s:mode_color = {'i': '#7ec16e', 'v': '#c18ee0', 'V': '#c18ee0', "\<C-v>": '#c18ee0', 'R': '#e05561', 's': '#c18ee0'}
let s:nr_base = ''

function! s:CaptureNr() abort
    let l:fg = synIDattr(synIDtrans(hlID('CursorLineNr')), 'fg#')
    let s:nr_base = l:fg =~# '^#' ? l:fg : ''
endfunction

function! s:PaintMode(...) abort
    if !HirakuGet('numbers_by_mode', v:false)
        return
    endif
    let l:m = a:0 ? a:1 : mode()[0]
    let l:c = get(s:mode_color, l:m, s:nr_base)
    if l:c !=# ''
        execute 'silent! hi CursorLineNr gui=bold guifg=' . l:c
    endif
endfunction

" ---------------------------------------------------------------- barra de status
function! IcaroCocCounts() abort
    let l:i = get(b:, 'coc_diagnostic_info', {})
    let l:out = []
    if get(l:i, 'error', 0) | call add(l:out, 'E:' . l:i.error) | endif
    if get(l:i, 'warning', 0) | call add(l:out, 'W:' . l:i.warning) | endif
    return join(l:out, ' ')
endfunction

function! IcaroHunks() abort
    if !exists('*GitGutterGetHunkSummary')
        return ''
    endif
    let [l:a, l:m, l:r] = GitGutterGetHunkSummary()
    return (l:a + l:m + l:r) == 0 ? '' : printf('+%d ~%d -%d', l:a, l:m, l:r)
endfunction

function! IcaroMacro() abort
    let l:r = reg_recording()
    return l:r ==# '' ? '' : 'gravando @' . l:r
endfunction

" Monta as seções do airline com os pedaços ligados no app. O crédito fica
" sempre no fim (o config/credit.vim cuida dele).
function! HirakuAirlineSections() abort
    let W = {k, d -> HirakuGet('sl_' . k, d) ? 1 : 0}
    let g:airline_section_a = W('mode', 1) ? '%{IcaroModeLabel()}' : ''
    let l:b = []
    if W('project', 0) | call add(l:b, '%{fnamemodify(getcwd(), ":t")}') | endif
    if W('branch', 1) | call add(l:b, '%{IcaroGitBranch()}') | endif
    if W('diff', 1) | call add(l:b, '%{IcaroHunks()}') | endif
    let g:airline_section_b = join(l:b, ' ')
    let l:c = []
    if W('theme', 1) | call add(l:c, '%{IcaroThemeBadge()}') | endif
    if W('file', 1) | call add(l:c, '%f%m') | endif
    let g:airline_section_c = join(l:c, ' › ') . (W('macro', 1) ? ' %{IcaroMacro()}' : '')
    let l:x = []
    if W('diagnostics', 1) | call add(l:x, '%{IcaroCocCounts()}') | endif
    if W('filetype', 1) | call add(l:x, '%{&filetype}') | endif
    if W('encoding', 0) | call add(l:x, '%{&fenc !=# "" ? &fenc : &enc} %{&ff}') | endif
    let g:airline_section_x = join(l:x, ' ')
    let g:airline_section_y = W('toggles', 1) ? '%{AutocompleteStatus()} %{InlayHintStatus()} %{AutoPairsStatus()}' : ''
    let l:z = []
    if W('location', 1) | call add(l:z, '%l:%v') | endif
    if W('progress', 1) | call add(l:z, '%3p%%') | endif
    if W('clock', 1) | call add(l:z, '%{IcaroClock()}') | endif
    call add(l:z, '%{CreditFooter()}')
    let g:airline_section_z = join(l:z, ' ‹ ')
endfunction

" ---------------------------------------------------------------- abas e árvore
function! s:Tabs() abort
    let l:n = HirakuGet('tab_numbers', 'none')
    let g:airline#extensions#tabline#buffer_idx_mode = l:n ==# 'ordinal' ? 1 : 0
    let g:airline#extensions#tabline#buffer_nr_show = l:n ==# 'buffer_id' ? 1 : 0
    let g:airline#extensions#tabline#show_close_button = HirakuGet('tab_close', v:false) ? 1 : 0
    if l:n ==# 'ordinal'
        for l:i in range(1, 9)
            execute 'nmap <silent> <leader>' . l:i . ' <Plug>AirlineSelectTab' . l:i
        endfor
    endif
endfunction

function! s:Tree() abort
    let g:NERDTreeWinPos = HirakuGet('tree_position', 'left') ==# 'right' ? 'right' : 'left'
    let g:NERDTreeWinSize = HirakuGet('tree_width', 30)
    let g:NERDTreeShowHidden = HirakuGet('tree_hidden', v:true) ? 1 : 0
    let g:NERDTreeGitStatusEnable = HirakuGet('tree_git', v:true) ? 1 : 0
endfunction

" ---------------------------------------------------------------- layouts
let s:enunciados = ['enunciado.md', 'enunciado.txt', 'problema.md', 'problema.txt', 'problem.md', 'problem.txt', 'statement.md', 'statement.txt']

function! s:CodeWin() abort
    for l:w in range(1, winnr('$'))
        let l:b = winbufnr(l:w)
        if getbufvar(l:b, '&buftype') ==# '' && getbufvar(l:b, '&filetype') !=# 'nerdtree' && !getbufvar(l:b, 'icaro_enunciado', 0)
            return l:w
        endif
    endfor
    return 0
endfunction

function! s:Terminal() abort
    if !has('terminal')
        return
    endif
    execute 'botright terminal ++rows=' . HirakuGet('layout_terminal', 10)
    setlocal nobuflisted
    wincmd p
endfunction

function! s:Study() abort
    let l:file = ''
    for l:f in s:enunciados
        if filereadable(l:f) | let l:file = l:f | break | endif
    endfor
    if l:file !=# ''
        execute 'topleft vsplit ' . fnameescape(l:file)
    else
        topleft vnew
        setlocal buftype=nofile bufhidden=wipe noswapfile filetype=markdown
        call setline(1, ['# Enunciado', '', 'Cole o enunciado aqui, ou crie enunciado.md nesta pasta', 'e ele abre sozinho do lado no layout Estudo.'])
    endif
    let b:icaro_enunciado = 1
    setlocal wrap linebreak
    execute 'vertical resize ' . float2nr(&columns * 0.42)
    wincmd p
endfunction

function! s:CloseExtras() abort
    silent! NERDTreeClose
    if exists('#goyo')
        silent! Goyo!
    endif
    for l:w in reverse(range(1, winnr('$')))
        let l:b = winbufnr(l:w)
        if (getbufvar(l:b, '&buftype') ==# 'terminal' || getbufvar(l:b, 'icaro_enunciado', 0)) && winnr('$') > 1
            execute l:w . 'close!'
        endif
    endfor
endfunction

function! HirakuLayout(name) abort
    call s:CloseExtras()
    let l:w = s:CodeWin()
    if l:w | execute l:w . 'wincmd w' | endif
    if a:name ==# 'ide'
        if exists(':NERDTree') | NERDTree | wincmd p | endif
        call s:Terminal()
    elseif a:name ==# 'estudo'
        call s:Study()
        call s:Terminal()
    elseif a:name ==# 'zen'
        if exists(':Goyo')
            let g:goyo_width = HirakuGet('zen_width', 100)
            Goyo
        else
            echohl WarningMsg | echom 'Layout Zen: ligue o "Modo foco (goyo)" no app (Descobrir).' | echohl None
        endif
    endif
    let l:w = s:CodeWin()
    if l:w | execute l:w . 'wincmd w' | endif
endfunction

command! -nargs=? -complete=customlist,s:LayoutNames Layout call HirakuLayout(<q-args> ==# '' ? 'normal' : <q-args>)
function! s:LayoutNames(...) abort
    return ['ide', 'estudo', 'zen', 'normal']
endfunction

function! s:Start() abort
    if argc() > 0 && isdirectory(argv(0))
        return
    endif
    let l:start = HirakuGet('layout_start', 'nenhum')
    if l:start !=# 'nenhum'
        call HirakuLayout(l:start)
    elseif HirakuGet('tree_open_start', v:false) && exists(':NERDTree')
        NERDTree | wincmd p
    endif
endfunction

" ---------------------------------------------------------------- aplicar
function! HirakuApplyLook() abort
    let &foldcolumn = HirakuGet('foldcolumn', v:false) ? 1 : 0
    let g:goyo_width = HirakuGet('zen_width', 100)
    call s:Cursor()
    call s:Tabs()
    call s:Tree()
    call HirakuAirlineSections()
    if exists(':AirlineRefresh')
        silent! AirlineRefresh
    endif
    call s:Colors()
    call s:CaptureNr()
    call s:PaintMode()
endfunction

augroup hiraku_look
    autocmd!
    autocmd ColorScheme * call s:Colors() | call s:CaptureNr() | call s:PaintMode()
    autocmd InsertEnter * call s:PaintMode(v:insertmode ==# 'r' ? 'R' : 'i')
    autocmd InsertLeave * call s:PaintMode('n')
    if exists('##ModeChanged')
        autocmd ModeChanged *:[vVsS\x16]* call s:PaintMode()
        autocmd ModeChanged [vVsS\x16]*:* call s:PaintMode()
    endif
    autocmd VimEnter * ++once call s:Start()
augroup END
