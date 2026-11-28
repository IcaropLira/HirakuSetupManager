require("icaro.ui")
local nf = vim.g.icaro_nerd_font
local H = require("icaro.hiraku")
-- opção do app (Neovim → Personalizar); `d` quando o app não define
local function O(k, d) local v = H.get(k, d); if v == nil then return d end; return v end

return {
  { "nvim-lua/plenary.nvim", lazy = true },
  { "MunifTanjim/nui.nvim", lazy = true },
  { "nvim-tree/nvim-web-devicons", lazy = true, enabled = nf },

  -- Statusline + header (winbar). O header some/volta com Shift+F12.
  {
    "nvim-lualine/lualine.nvim",
    event = "VeryLazy",
    opts = function()
      local themes = require("icaro.themes")
      local toggles = require("icaro.toggles")
      -- Powerline: com Nerd Font usamos os separadores clássicos; sem ela,
      -- caímos para caracteres ASCII seguros.
      -- Estilo das barras (app → Neovim → Estilos → Barras): separadores e conteúdo.
      local STYLES = {
        powerline = { nf and { left = "", right = "" } or { left = "|", right = "|" }, nf and { left = "", right = "" } or { left = ">", right = "<" } },
        slant = { { left = "/", right = "/" }, nf and { left = "", right = "" } or { left = "/", right = "/" } },
        bubbles = { { left = "·", right = "·" }, nf and { left = "", right = "" } or { left = "(", right = ")" } },
        blocks = { { left = "│", right = "│" }, { left = "", right = "" } },
      }
      local style = STYLES[H.get("statusline_style", "powerline")] or STYLES.powerline
      local sep, sec = style[1], style[2]
      local function lsp_names()
        local names = {}
        for _, c in ipairs(vim.lsp.get_clients({ bufnr = 0 })) do names[#names + 1] = c.name end
        return #names > 0 and ((nf and " " or "LSP ") .. table.concat(names, ",")) or ""
      end
      local no_quiet = function() return not vim.g.icaro_quiet end
      local winbar_off = { "neo-tree", "dashboard", "icaro-runner", "icaro-cheatsheet", "lazy", "mason",
        "TelescopePrompt", "trouble", "qf", "help", "snacks_dashboard" }
      local file_cond = function() return vim.bo.buftype == "" end

      -- ---- header responsivo ----
      -- Na captura, a janela estreita cortava o crédito ("Config:") porque tudo disputava a mesma
      -- linha. Agora o que é opcional (subtítulo do tema, branch) só aparece se SOBRAR espaço,
      -- e o crédito nunca é cortado.
      local CREDIT = "Config: Ícaro Lira"
      local function win_info()
        local w = vim.g.statusline_winid
        if not w or w == 0 or not vim.api.nvim_win_is_valid(w) then w = vim.api.nvim_get_current_win() end
        return vim.api.nvim_win_get_width(w), vim.api.nvim_win_get_buf(w)
      end
      local function spare()
        local width, buf = win_info()
        local name = vim.fn.fnamemodify(vim.api.nvim_buf_get_name(buf), ":~:.")
        local used = vim.fn.strdisplaywidth(themes.badge()) + math.min(vim.fn.strdisplaywidth(name), 40)
          + vim.fn.strdisplaywidth(CREDIT) + 22 -- paddings, ícone, "●" e separadores
        return width - used, buf
      end
      local function show_subtitle()
        local sub = themes.current().subtitle or ""
        local room = spare()
        return file_cond() and sub ~= "" and room >= vim.fn.strdisplaywidth(sub) + 4
      end
      local function show_branch()
        if not file_cond() then return false end
        local room, buf = spare()
        local sub = themes.current().subtitle or ""
        if show_subtitle() then room = room - vim.fn.strdisplaywidth(sub) - 4 end
        return room >= vim.fn.strdisplaywidth(vim.b[buf].gitsigns_head or "main") + 6
      end
      return {
        options = {
          theme = "auto", -- trocado em config() pelo tema gerado (icaro/lualine_theme.lua)
          globalstatus = H.get("statusline_global", true) ~= false,
          component_separators = sep,
          section_separators = sec,
          disabled_filetypes = { statusline = { "dashboard" }, winbar = winbar_off },
        },
        sections = (function()
          -- cada pedaço da barra liga/desliga no app (Barra de status)
          local function W(k, d) return O("sl_" .. k, d) ~= false end
          local a, b, c, x, y, z = {}, {}, {}, {}, {}, {}
          local function add(t, on, item) if on then t[#t + 1] = item end end
          add(a, W("mode", true), { "mode", fmt = function(s) return s:sub(1, 1) .. s:sub(2):lower() end })
          add(b, W("project", false), { function() return vim.fn.fnamemodify(vim.fn.getcwd(), ":t") end, icon = nf and "󰉋" or nil })
          add(b, W("branch", true), { "branch", icon = nf and " " or "git:" })
          add(b, W("diff", true), { "diff", symbols = nf and { added = " ", modified = " ", removed = " " } or { added = "+", modified = "~", removed = "-" } })
          add(c, W("file", false), { "filename", path = 1, shorting_target = 40,
            symbols = { modified = " ●", readonly = nf and " " or " [ro]", unnamed = "[sem nome]" } })
          add(c, W("diagnostics", true), { "diagnostics", cond = function() return not vim.g.icaro_quiet and toggles.s.diag end,
            symbols = nf and { error = " ", warn = " ", info = " ", hint = "󰌵 " } or { error = "E:", warn = "W:", info = "I:", hint = "H:" } })
          add(c, W("macro", true), { function()
            local r = vim.fn.reg_recording()
            return r ~= "" and ("gravando @" .. r) or ""
          end, color = { fg = "#e05561", gui = "bold" } })
          add(x, W("toggles", true), { toggles.ac_label, color = function()
            return { fg = (not vim.g.icaro_quiet and toggles.completion_enabled()) and "#7ec16e" or "#d0707a" }
          end })
          add(x, W("lsp", true), lsp_names)
          add(x, W("encoding", false), "encoding")
          add(x, W("encoding", false), "fileformat")
          add(x, W("filetype", true), "filetype")
          add(y, W("progress", true), "progress")
          add(z, W("location", true), "location")
          add(z, W("clock", true), { function() return os.date("%H:%M") end })
          return { lualine_a = a, lualine_b = b, lualine_c = c, lualine_x = x, lualine_y = y, lualine_z = z }
        end)(),
        winbar = O("winbar_content", "tema") ~= "tema" and {
          lualine_b = {
            { "filetype", icon_only = true, colored = false, padding = { left = 1, right = 0 },
              cond = function() return nf and file_cond() end },
            { "filename", path = 1, shorting_target = 40, cond = file_cond,
              symbols = { modified = " ●", readonly = " ", unnamed = "[sem nome]" } },
          },
          lualine_c = O("winbar_content", "tema") == "simbolos" and { {
            function() return require("nvim-navic").get_location() end,
            cond = function() return package.loaded["nvim-navic"] ~= nil and require("nvim-navic").is_available() end,
          } } or {},
          lualine_z = { { function() return CREDIT end, cond = file_cond } },
        } or {
          lualine_a = { { function() return themes.badge() end, cond = file_cond } },
          lualine_b = {
            -- ícone do tipo de arquivo (só com Nerd Font + devicons)
            { "filetype", icon_only = true, colored = false, padding = { left = 1, right = 0 },
              cond = function() return nf and file_cond() end },
            { "filename", path = 1, shorting_target = 40, cond = file_cond,
              symbols = { modified = " ●", readonly = " ", unnamed = "[sem nome]" } },
          },
          lualine_c = { { function() return (themes.current().subtitle or "") end, cond = show_subtitle,
            color = { gui = "italic" } } },
          lualine_y = { { "branch", icon = nf and "" or "git:", cond = show_branch } },
          lualine_z = { { function() return CREDIT end, cond = file_cond } },
        },
        inactive_winbar = {
          lualine_b = { { "filename", path = 1, shorting_target = 40, cond = file_cond } },
          lualine_z = { { function() return CREDIT end, cond = file_cond } },
        },
        extensions = { "neo-tree", "lazy", "mason", "quickfix", "trouble" },
      }
    end,
    config = function(_, opts)
      -- Cores da barra derivadas do tema ativo: o modo Insert vira uma variação da cor
      -- principal (não mais o verde fixo) e todo texto é checado por contraste.
      local lt = require("icaro.lualine_theme")
      local function apply()
        local o = vim.deepcopy(opts)
        o.options.theme = lt.build()
        require("lualine").setup(o)
        require("icaro.toggles").reapply_header()
      end
      apply()
      vim.api.nvim_create_autocmd("ColorScheme", {
        group = vim.api.nvim_create_augroup("icaro_lualine_theme", { clear = true }),
        callback = function() vim.schedule(apply) end,
      })
    end,
  },

  -- Notificações modernas + command line flutuante.
  -- Isso substitui mensagens que costumavam poluir o rodapé por uma UI
  -- muito mais limpa, especialmente em compilação/LSP.
  {
    "rcarriga/nvim-notify",
    event = "VeryLazy",
    opts = {
      timeout = 2500,
      stages = "fade_in_slide_out",
      render = O("notify_style", "compact"),
      max_width = 70,
      max_height = 12,
      top_down = false,
      background_colour = "#09090b",
    },
    config = function(_, opts)
      local notify = require("notify")
      notify.setup(opts)
      vim.notify = notify
    end,
  },

  {
    "folke/noice.nvim",
    event = "VeryLazy",
    dependencies = { "MunifTanjim/nui.nvim", "rcarriga/nvim-notify" },
    opts = {
      lsp = {
        -- O progresso do LSP ("✓ Validate documents jdtls" a cada tecla) fica ESCONDIDO por
        -- padrão (veja routes abaixo). :LspProgress liga/desliga.
        progress = { enabled = true },
        -- a assinatura de método é nossa (icaro/signature.lua): compacta e controlada
        -- pelo Shift+F3. A do noice listava todas as sobrecargas com documentação.
        signature = { enabled = false },
        override = {
          ["vim.lsp.util.convert_input_to_markdown_lines"] = true,
          ["vim.lsp.util.stylize_markdown"] = true,
        },
      },
      routes = {
        { filter = { event = "lsp", kind = "progress", cond = function() return not vim.g.icaro_lsp_progress end },
          opts = { skip = true } },
      },
      presets = {
        bottom_search = true,
        command_palette = true,
        long_message_to_split = true,
        inc_rename = false,
        lsp_doc_border = O("float_border", "rounded") ~= "none",
      },
      cmdline = { view = O("cmdline_style", "centro") == "embaixo" and "cmdline" or "cmdline_popup" },
      views = {
        cmdline_popup = {
          position = { row = O("cmdline_style", "centro") == "topo" and 2 or "30%", col = "50%" },
          size = { width = 70, height = "auto" },
          border = { style = O("float_border", "rounded") },
        },
      },
    },
  },

  -- Indentação com uma linha de escopo animada ao redor do bloco atual.
  {
    "echasnovski/mini.indentscope",
    version = false,
    event = "VeryLazy",
    opts = {
      symbol = O("indent_char", "│"),
      draw = { delay = 60, animation = function() return 1 end },
      options = { try_as_border = true },
    },
  },

  -- Barra de scrollbar lateral com diagnóstico e posição no arquivo.
  {
    "petertriho/nvim-scrollbar",
    -- o v2 (nov/2026) reescreveu a configuração inteira; fica no v1 até migrarmos
    branch = "v1",
    event = "VeryLazy",
    opts = {
      -- search = false: o handler de busca exige o plugin nvim-hlslens e, sem ele, mostrava
      -- "[scrollbar.nvim] hlslens module not available" ao abrir arquivos.
      handlers = { cursor = true, diagnostic = O("scrollbar_diagnostics", true) ~= false, gitsigns = O("scrollbar_git", true) ~= false, search = false },
      marks = {
        Cursor = { text = "▎", priority = 0 },
        Search = { text = { "▎", "▎" }, priority = 10 },
        Error = { text = { "▎", "▎" }, priority = 11 },
        Warn = { text = { "▎", "▎" }, priority = 12 },
        Info = { text = { "▎", "▎" }, priority = 13 },
        Hint = { text = { "▎", "▎" }, priority = 14 },
        Misc = { text = { "▎", "▎" }, priority = 15 },
      },
      excluded_filetypes = { "prompt", "TelescopePrompt", "neo-tree", "dashboard" },
    },
  },

  -- Destaca referências do símbolo sob o cursor.
  {
    "RRethy/vim-illuminate",
    event = "VeryLazy",
    opts = {
      delay = 100,
      large_file_cutoff = 2000,
      min_count_to_highlight = 2,
      filetypes_denylist = { "neo-tree", "dashboard", "TelescopePrompt", "lazy", "mason", "help", "qf" },
    },
    -- vim-illuminate NÃO usa setup(); a API correta é configure().
    -- Sem isso, o lazy.nvim tenta require("illuminate").setup() e gera:
    -- "loader.lua:... attempt to call field 'setup' (a nil value)".
    config = function(_, opts)
      require("illuminate").configure(opts)
    end,
  },

  -- TODO/FIXME/NOTE ficam visíveis e pesquisáveis.
  {
    "folke/todo-comments.nvim",
    event = "VeryLazy",
    dependencies = { "nvim-lua/plenary.nvim" },
    opts = {},
  },

  -- Abas de buffers
  {
    "akinsho/bufferline.nvim",
    event = "VeryLazy",
    version = "*",
    opts = {
      options = {
        mode = "buffers",
        diagnostics = O("tab_diagnostics", true) ~= false and "nvim_lsp" or false,
        always_show_bufferline = O("tab_always", true) ~= false,
        separator_style = nf and O("tab_separator", "slant") or "thin",
        show_buffer_icons = O("tab_icons", true) ~= false,
        show_buffer_close_icons = O("tab_close", false) == true,
        show_close_icon = false,
        numbers = O("tab_numbers", "none"),
        offsets = { { filetype = "neo-tree", text = "Explorer", highlight = "Directory", text_align = "left", separator = true } },
      },
    },
  },

  -- Explorer (F2 / :Nt)
  {
    "nvim-neo-tree/neo-tree.nvim",
    branch = "v3.x",
    cmd = "Neotree",
    dependencies = { "nvim-lua/plenary.nvim", "MunifTanjim/nui.nvim", nf and "nvim-tree/nvim-web-devicons" or nil },
    opts = {
      close_if_last_window = true,
      popup_border_style = O("float_border", "rounded") == "none" and "solid" or O("float_border", "rounded"),
      enable_git_status = O("tree_git", true) ~= false,
      enable_diagnostics = true,
      default_component_configs = {
        indent = { with_expanders = true },
        git_status = { symbols = nf and nil or { added = "+", modified = "~", deleted = "x", renamed = "r", untracked = "?", ignored = "i", unstaged = "u", staged = "s", conflict = "!" } },
      },
      window = { position = O("tree_position", "left"), width = O("tree_width", 32), mappings = { ["<space>"] = "none", ["l"] = "open", ["h"] = "close_node" } },
      filesystem = {
        follow_current_file = { enabled = true },
        use_libuv_file_watcher = true,
        hijack_netrw_behavior = "open_default",
        filtered_items = { visible = false, hide_dotfiles = O("tree_hidden", true) == false, hide_gitignored = true },
      },
    },
    init = function()
      -- `nvim .` ou `nvim pasta/` abre o explorer
      vim.api.nvim_create_autocmd("BufEnter", {
        once = true,
        callback = function()
          local a = vim.fn.argv(0)
          if a ~= "" and vim.fn.isdirectory(a) == 1 then require("neo-tree") end
        end,
      })
    end,
  },

  -- Guias de indentação
  {
    "lukas-reineke/indent-blankline.nvim",
    main = "ibl",
    event = "VeryLazy",
    opts = { indent = { char = O("indent_char", "│"), tab_char = O("indent_char", "│") }, scope = { show_start = false, show_end = false } },
  },

  -- Cursor e seleção com pequenos detalhes visuais, sem animações pesadas.
  {
    "echasnovski/mini.cursorword",
    version = false,
    event = "VeryLazy",
    opts = { delay = 150 },
  },

  -- Dica de atalhos ao apertar <leader>
  {
    "folke/which-key.nvim",
    event = "VeryLazy",
    opts = {
      preset = "modern",
      spec = {
        { "<leader>f", group = "buscar" }, { "<leader>h", group = "git" }, { "<leader>x", group = "diagnósticos" },
        { "<leader>b", group = "buffers" }, { "<leader>c", group = "código" },
      },
    },
  },

  -- Tela inicial
  {
    "nvimdev/dashboard-nvim",
    event = "VimEnter",
    -- só carrega a tela inicial se o nvim abrir SEM arquivo (`nvim arquivo.java` pula isso)
    cond = function() return vim.fn.argc() == 0 end,
    opts = function()
      local header = {
        "",
        "  ██╗ ██████╗ █████╗ ██████╗  ██████╗     ██╗     ██╗██████╗  █████╗  ",
        "  ██║██╔════╝██╔══██╗██╔══██╗██╔═══██╗    ██║     ██║██╔══██╗██╔══██╗ ",
        "  ██║██║     ███████║██████╔╝██║   ██║    ██║     ██║██████╔╝███████║ ",
        "  ██║██║     ██╔══██║██╔══██╗██║   ██║    ██║     ██║██╔══██╗██╔══██║ ",
        "  ██║╚██████╗██║  ██║██║  ██║╚██████╔╝    ███████╗██║██║  ██║██║  ██║ ",
        "  ╚═╝ ╚═════╝╚═╝  ╚═╝╚═╝  ╚═╝ ╚═════╝     ╚══════╝╚═╝╚═╝  ╚═╝╚═╝  ╚═╝ ",
        "",
      }
      local function item(icon, desc, key, action)
        return { icon = (nf and icon or "") .. " ", desc = desc .. string.rep(" ", 24 - #desc), key = key, key_format = " %s", action = action, group = "Identifier" }
      end
      return {
        theme = "doom",
        hide = { statusline = false, tabline = false, winbar = false },
        config = {
          header = header,
          center = {
            item("", "Novo arquivo", "n", "enew"),
            item("", "Buscar arquivo", "f", "Telescope find_files"),
            item("", "Arquivos recentes", "r", "Telescope oldfiles"),
            item("", "Buscar texto", "g", "Telescope live_grep"),
            item("", "Escolher tema", "t", "ThemeList"),
            item("", "Atalhos (F12)", "k", "Cs"),
            item("󰒲", "Plugins (Lazy)", "l", "Lazy"),
            item("", "Sair", "q", "qa"),
          },
          footer = function() return { "", "Config: Ícaro Lira  •  F1 troca o tema  •  F12 mostra os atalhos" } end,
        },
      }
    end,
  },
}
