-- Plugins visuais que o app liga (Neovim → Personalizar): começam desligados e
-- o lazy baixa na próxima vez que o Neovim abrir.
local hiraku = require("icaro.hiraku")
local on = function(key) return hiraku.plugin(key, false) end

return {
  -- ( [ { de cada nível com uma cor (Indentação).
  { "HiPhish/rainbow-delimiters.nvim", enabled = on("rainbow"), event = { "BufReadPost", "BufNewFile" }, submodules = false },

  -- Rastro curto do cursor ao pular (Cursor e rolagem).
  { "sphamba/smear-cursor.nvim", enabled = on("smear"), event = "VeryLazy", opts = { stiffness = 0.7, trailing_stiffness = 0.45 } },

  -- Ctrl+d/u/f/b animados (Cursor e rolagem).
  { "karb94/neoscroll.nvim", enabled = on("neoscroll"), event = "VeryLazy", opts = { duration_multiplier = 0.6, hide_cursor = false } },

  -- Trilha de símbolos no header: função/classe onde o cursor está (Abas e topo).
  {
    "SmiteshP/nvim-navic",
    enabled = hiraku.get("winbar_content", "tema") == "simbolos",
    event = "LspAttach",
    opts = { lsp = { auto_attach = true }, highlight = true, separator = " › ", depth_limit = 5, lazy_update_context = true },
  },
}
