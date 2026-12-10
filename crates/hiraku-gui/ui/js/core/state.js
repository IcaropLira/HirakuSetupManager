// Estado da interface. O que muda vive em `S` (um import ES não pode ser
// reatribuído): S.INFO, S.SNAP, S.VIEW...

export const S = {
  INFO: null,  // ambiente, versão, primeira execução
  SNAP: null,  // módulos, conflitos, relatório, catálogo, settings
  VIEW: "home",
  SYNC: null,  // {only, lines:[], progress, startedAt}
  CONFLICT_SEL: 0,
  MOD_FILTER: "all",
  MOD_TAG: "",     // filtro "Para" da página Módulos (vim, tmux, kitty...)
  MOD_Q: "",       // busca da página Módulos
  CZ_TAG: "",      // filtro "Para" do Personalizar
  CZ_MOD: null,  // programa aberto em Personalizar
  ALIAS: null,  // linhas `alias vim=nvim` achadas nos arquivos do shell
  CZ_SEC: {},  // seção aberta em cada programa
  CZ_Q: "",  // busca dentro do programa
  CZ_CAT: {},  // categoria aberta em cada programa
  SUDO: null,  // sudo_status: { available, pm, file, rule, packages, status: { on, wide, covered, missing } }
  ST_TAB: "look",
  APP_UPDATE: null,  // {update, version, ready} ou {manual: release do GitHub, version}
  WZ: null,
  HIST: [],
  APPS: null,    // central de apps (catálogo + o que está instalado)
  PROFILES: [],  // perfis (os do usuário e os prontos)  // linha do tempo (mais nova primeiro)
  DONE: null,  // resumo do último sync no dock ({report, was} ou {error})
  LASTLOG: [],  // linhas do último sync desta janela
};

export const PREV = {};          // "kitty.palette" -> {valor: {background: "#..", ...}}
export const UI = Object.assign({ theme: "auto", accent: "#c2577f", font: "serif", live: true, every: 86400, autoApp: true, review: false },
  JSON.parse(localStorage.getItem("hsm.ui") || "{}"));
export const saveUI = () => localStorage.setItem("hsm.ui", JSON.stringify(UI));
