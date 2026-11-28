-- Usado pelo install.sh (modo headless): instala parsers do Treesitter e os
-- servidores LSP do Mason ANTES do primeiro uso, mostrando o progresso.
-- Nunca falha o instalador: sem internet ou com limite da API do GitHub, só avisa.
local M = {}

local function say(msg) io.stdout:write(msg .. "\n"); io.stdout:flush() end

--- Versões testadas dos plugins (hiraku-lock.json, gravado pelo app) por cima do
--- lazy-lock.json; depois o `Lazy! restore` deixa cada plugin exatamente nelas.
--- Assim uma versão nova de um plugin, que ainda não passou pelos testes do
--- hiraku, nunca chega sozinha (foi assim que o nvim-scrollbar v2 quebrou o config).
function M.lock()
  local dir = vim.fn.stdpath("config")
  local function read(path)
    local f = io.open(path, "r")
    if not f then return nil end
    local ok, data = pcall(vim.json.decode, f:read("*a"))
    f:close()
    return ok and type(data) == "table" and data or nil
  end
  local tested = read(dir .. "/hiraku-lock.json")
  if not tested then say("hiraku-lock.json ausente: mantive o lazy-lock.json."); return end
  local lock = read(dir .. "/lazy-lock.json") or {}
  local changed = 0
  for name, entry in pairs(tested) do
    local cur = lock[name]
    if not cur or cur.commit ~= entry.commit or cur.branch ~= entry.branch then
      lock[name] = entry
      changed = changed + 1
    end
  end
  -- mesmo formato do lazy: uma linha por plugin, em ordem alfabética
  local names = vim.tbl_keys(lock)
  table.sort(names)
  local lines = { "{" }
  for i, name in ipairs(names) do
    local e = lock[name]
    lines[#lines + 1] = string.format('  %s: { "branch": %s, "commit": %s }%s', vim.json.encode(name),
      vim.json.encode(e.branch or "main"), vim.json.encode(e.commit or ""), i < #names and "," or "")
  end
  lines[#lines + 1] = "}"
  local f = io.open(dir .. "/lazy-lock.json", "w")
  if not f then say("! não consegui gravar o lazy-lock.json"); return end
  f:write(table.concat(lines, "\n") .. "\n")
  f:close()
  say(string.format("• Plugins: %d versão(ões) testada(s) aplicada(s) ao lazy-lock.json", changed))
end

function M.run()
  local ok_lazy, lazy = pcall(require, "lazy")
  if not ok_lazy then say("lazy.nvim indisponível — pulei o bootstrap."); return end

  -- 1) parsers do Treesitter
  pcall(lazy.load, { plugins = { "nvim-treesitter" } })
  say("• Treesitter: compilando parsers (c, cpp, java, python, lua, vim, bash, json, markdown)…")
  pcall(vim.cmd, "TSInstallSync! c cpp java python lua vim vimdoc bash json markdown markdown_inline query")

  -- 2) servidores LSP (Mason)
  pcall(lazy.load, { plugins = { "mason.nvim" } })
  local ok, reg = pcall(require, "mason-registry")
  if not ok then say("Mason indisponível — os servidores LSP serão instalados no primeiro uso."); return end

  local refreshed = nil
  reg.refresh(function(success) refreshed = success end)
  vim.wait(60000, function() return refreshed ~= nil end, 100)
  if not refreshed then
    say("! Não consegui baixar o registro do Mason (sem internet ou limite da API do GitHub).")
    say("  Os servidores LSP serão tentados de novo quando você abrir o nvim.")
    return
  end

  local lsp = require("icaro.lsp")
  local pending = lsp.missing(reg)
  if #pending == 0 then say("• LSP: nada a instalar (já existe no sistema ou no Mason).") end
  for _, pkg in ipairs(pending) do
    say("• LSP: instalando " .. pkg.name .. "…")
    local done = false
    pkg:install():once("closed", function() done = true end)
    vim.wait(600000, function() return done end, 200)
    say(pkg:is_installed() and ("  ✓ " .. pkg.name) or ("  ! " .. pkg.name .. " falhou (veja :Mason)"))
  end
end

return M
