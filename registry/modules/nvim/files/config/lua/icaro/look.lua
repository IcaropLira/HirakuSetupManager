-- Visual escolhido no app (Neovim → Personalizar) que não depende de plugin:
-- cores por cima do tema (Criador de tema), cursor, margem, bordas e layouts.
-- Reaplicado sozinho quando o app grava o hiraku.json.
local H = require("icaro.hiraku")
local M = {}

local function color(k)
  local v = H.get("color_" .. k, "")
  return (type(v) == "string" and v:match("^#%x%x%x%x%x%x$")) and v or nil
end

-- junta com o que o tema já define (não perde negrito, itálico...)
local function hl(group, spec)
  local cur = vim.api.nvim_get_hl(0, { name = group, link = false })
  pcall(vim.api.nvim_set_hl, 0, group, vim.tbl_extend("force", cur, spec))
end

-- ---------------------------------------------------------------- Criador de tema
local FG = {
  fg = { "Normal" },
  comment = { "Comment", "@comment" },
  string = { "String", "@string" },
  ["function"] = { "Function", "@function", "@function.call", "@function.method", "@function.method.call", "@method", "@function.builtin" },
  type = { "Type", "Structure", "@type", "@type.builtin", "@lsp.type.class", "@lsp.type.struct" },
  keyword = { "Keyword", "Statement", "Conditional", "Repeat", "@keyword", "@keyword.return", "@keyword.function",
    "@keyword.conditional", "@keyword.repeat", "@conditional", "@repeat" },
  operator = { "Operator", "@operator" },
  number = { "Number", "Float", "Boolean", "Constant", "@number", "@boolean", "@constant" },
  linenr = { "LineNr", "LineNrAbove", "LineNrBelow" },
  linenr_current = { "CursorLineNr" },
  error = { "DiagnosticError", "ErrorMsg" },
  warn = { "DiagnosticWarn", "WarningMsg" },
  info = { "DiagnosticInfo", "DiagnosticHint" },
  border = { "WinSeparator", "VertSplit", "FloatBorder" },
}
local BG = {
  bg = { "Normal", "NormalNC", "SignColumn", "EndOfBuffer", "FoldColumn" },
  statusline = { "StatusLine", "StatusLineNC" },
  tabline = { "TabLine", "TabLineFill", "BufferLineFill", "BufferLineBackground" },
  cursorline = { "CursorLine", "CursorColumn" },
  visual = { "Visual" },
  search = { "Search", "IncSearch", "CurSearch" },
  popup = { "Pmenu", "NormalFloat", "FloatBorder" },
}
local UNDER = { error = "DiagnosticUnderlineError", warn = "DiagnosticUnderlineWarn", info = "DiagnosticUnderlineInfo" }

function M.colors()
  for k, groups in pairs(FG) do
    local c = color(k)
    if c then for _, g in ipairs(groups) do hl(g, { fg = c }) end end
  end
  for k, groups in pairs(BG) do
    local c = color(k)
    if c then for _, g in ipairs(groups) do hl(g, { bg = c }) end end
  end
  for k, g in pairs(UNDER) do
    local c = color(k)
    if c then hl(g, { sp = c, undercurl = true }) end
  end
end

-- ---------------------------------------------------------------- cursor
local SHAPES = {
  moderno = "n-v-c-sm:block,i-ci-ve:ver25,r-cr-o:hor20",
  bloco = "a:block",
  barra = "a:ver25",
  sublinhado = "a:hor20",
}
function M.cursor()
  local g = SHAPES[H.get("cursor_shape", "moderno")] or SHAPES.moderno
  if H.get("cursor_blink", false) == true then g = g .. ",a:blinkwait600-blinkoff400-blinkon250" end
  vim.o.guicursor = g
end

-- ---------------------------------------------------------------- número por modo
local MODE_COLOR = { i = "#7ec16e", v = "#c18ee0", V = "#c18ee0", ["\22"] = "#c18ee0", R = "#e05561", s = "#c18ee0" }
local base_nr
local function capture_base()
  local cur = vim.api.nvim_get_hl(0, { name = "CursorLineNr", link = false })
  base_nr = cur.fg
end
local function paint_mode()
  if H.get("numbers_by_mode", false) ~= true then return end
  local m = vim.api.nvim_get_mode().mode:sub(1, 1)
  local c = MODE_COLOR[m]
  hl("CursorLineNr", { fg = c or base_nr, bold = true })
end

-- ---------------------------------------------------------------- margem e janelas
function M.window()
  vim.o.foldcolumn = H.get("foldcolumn", false) == true and "1" or "0"
  local border = H.get("float_border", "rounded")
  if vim.fn.exists("+winborder") == 1 then
    pcall(function() vim.o.winborder = border end)
  end
end

-- ---------------------------------------------------------------- layouts
local function open_terminal()
  local h = tonumber(H.get("layout_terminal", 10)) or 10
  vim.cmd("botright " .. h .. "new")
  vim.cmd("terminal")
  vim.bo.buflisted = false
  vim.cmd("stopinsert")
  vim.cmd("wincmd p")
end

local function code_window()
  for _, w in ipairs(vim.api.nvim_tabpage_list_wins(0)) do
    local b = vim.api.nvim_win_get_buf(w)
    if vim.bo[b].buftype == "" and vim.bo[b].filetype ~= "neo-tree" and not vim.b[b].icaro_enunciado then return w end
  end
end

local ENUNCIADO = { "enunciado.md", "enunciado.txt", "problema.md", "problema.txt", "problem.md", "problem.txt", "statement.md", "statement.txt" }

local function study()
  local file
  for _, f in ipairs(ENUNCIADO) do
    if vim.fn.filereadable(f) == 1 then file = f; break end
  end
  if file then
    vim.cmd("topleft vsplit " .. vim.fn.fnameescape(file))
  else
    vim.cmd("topleft vnew")
    vim.bo.buftype, vim.bo.bufhidden, vim.bo.swapfile = "nofile", "wipe", false
    vim.api.nvim_buf_set_lines(0, 0, -1, false, { "# Enunciado", "", "Cole o enunciado aqui, ou crie enunciado.md nesta pasta", "e ele abre sozinho do lado no layout Estudo." })
    vim.bo.filetype = "markdown"
  end
  vim.b.icaro_enunciado = true
  vim.wo.wrap, vim.wo.linebreak = true, true
  vim.cmd("vertical resize " .. math.floor(vim.o.columns * 0.42))
  vim.cmd("wincmd p")
end

local function close_extras()
  pcall(vim.cmd, "Neotree close")
  for _, w in ipairs(vim.api.nvim_tabpage_list_wins(0)) do
    local b = vim.api.nvim_win_get_buf(w)
    if (vim.bo[b].buftype == "terminal" or vim.b[b].icaro_enunciado) and #vim.api.nvim_tabpage_list_wins(0) > 1 then
      pcall(vim.api.nvim_win_close, w, true)
    end
  end
  if package.loaded["zen-mode"] and require("zen-mode.view").is_open() then require("zen-mode").close() end
end

function M.layout(name)
  name = name or "normal"
  close_extras()
  local w = code_window()
  if w then vim.api.nvim_set_current_win(w) end
  if name == "ide" then
    pcall(vim.cmd, "Neotree show")
    open_terminal()
  elseif name == "estudo" then
    study()
    open_terminal()
  elseif name == "zen" then
    local ok = pcall(vim.cmd, "ZenMode")
    if not ok then vim.notify("Layout Zen: ligue o \"Modo foco (zen-mode)\" no app (Descobrir).", vim.log.levels.WARN) end
  end
  local cw = code_window()
  if cw then vim.api.nvim_set_current_win(cw) end
end

function M.apply()
  M.cursor()
  M.window()
  M.colors()
  capture_base()
  paint_mode()
end

function M.setup()
  local group = vim.api.nvim_create_augroup("icaro_look", { clear = true })
  vim.api.nvim_create_autocmd("ColorScheme", {
    group = group,
    callback = function()
      M.colors()
      capture_base()
      paint_mode()
    end,
  })
  vim.api.nvim_create_autocmd("ModeChanged", { group = group, callback = paint_mode })
  vim.api.nvim_create_user_command("Layout", function(o) M.layout(o.args ~= "" and o.args or "normal") end, {
    nargs = "?",
    complete = function() return { "ide", "estudo", "zen", "normal" } end,
    desc = "Organizar as janelas: ide, estudo, zen ou normal",
  })
  -- ao abrir: o layout escolhido no app (só quando abre um arquivo ou nada)
  vim.api.nvim_create_autocmd("VimEnter", {
    group = group,
    once = true,
    callback = function()
      local a = vim.fn.argv(0)
      if a ~= "" and vim.fn.isdirectory(a) == 1 then return end
      vim.defer_fn(function()
        local start = H.get("layout_start", "nenhum")
        if start ~= "nenhum" then
          M.layout(start)
        elseif H.get("tree_open_start", false) == true then
          pcall(vim.cmd, "Neotree show")
        end
      end, 80)
    end,
  })
end

return M
