const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { getCurrentWindow } = window.__TAURI__.window;
const { getCurrentWebview } = window.__TAURI__.webview;

// OMA-Dock v1: cdock 화면 동작 그대로 + 공통 테마 6종 + 영어 기본/한국어 전환.
// 테마·언어는 설정 파일(~/.config/cdock/config.json)에 저장되고,
// localStorage에는 첫 화면 깜빡임을 줄이는 캐시만 둔다.
const THEMES = ["dark-green", "navy", "dark-gray", "caramel", "light-gray", "slate"];
const STR = {
  en: {
    dragMove: "Drag to move", systemMenu: "System menu", searchPh: "Search name / file",
    theme: "Theme", language: "Language", menu: "Menu", dark: "Dark", calm: "Calm",
    themes: { "dark-green": "Dark Green", navy: "Navy", "dark-gray": "Dark Gray", caramel: "Cafe Caramel", "light-gray": "Light Gray", slate: "Slate Blue" },
    addLabel: "Command · app name · path", addPh: "Type a name (e.g. dolphin)",
    addName: "Name (optional)", pickProgram: "Find program…", pickFolder: "Folder…",
    add: "Add", cancel: "Cancel", apply: "Apply", close: "Close",
    sizeLabel: "Custom size (width*height, 1–60)",
    iconTitle: "Change icon", iconPh: "Image file path or icon name",
    pickFile: "Choose file…", resetIcon: "Default",
    appsSearchPh: "Search by name", all: "All", favorites: "★ Favorites", clear: "Clear",
    addCount: (n) => `Add (${n})`, count: (n) => `${n}`,
    groupAll: (n) => `All (${n})`,
    groups: { "설정": "Settings", "시스템": "System", "인터넷": "Internet", "사무": "Office", "개발": "Development", "그래픽": "Graphics", "멀티미디어": "Multimedia", "게임": "Games", "교육": "Education", "과학": "Science", "유틸리티": "Utilities", "기타": "Other" },
    rowAdded: "Click to launch (already in dock)", rowNew: "Click to launch, check to add to dock",
    command: "command", dropOnly: "Only files or app icons can be added",
    iconChange: "Change icon…", iconChangeFor: (name) => `Change icon: ${name}`,
    remove: (name) => `Remove: ${name}`,
    pickAdd: "Find program / file to add…", appsAdd: "Add from system app menu…",
    importAll: "Add all installed apps", autoIcons: "Find icons automatically",
    favAdd: "★ Add favorite apps", showNames: "Show names",
    cellSizes: ["Small", "Normal", "Large", "Extra large"],
    cellSize: (now, next) => `Cell size: ${now} → ${next}`,
    gridSize: (c, r) => `Grid: ${c} × ${r}…`,
    themeNext: (now, next) => `🎨 Theme: ${now} → ${next}`,
    langToggle: "Language: English → 한국어",
    autostart: "Start at login", quit: "Quit",
    progApps: "Loading system apps…", progImportAll: "Adding all installed apps…", progAutoIcons: "Finding icons…", progFav: "Adding favorite apps…", progAdd: (n) => `Adding ${n} item(s)…`, addedDone: (n) => `Added ${n} item(s)`,
  },
  ko: {
    dragMove: "끌어서 이동", systemMenu: "시스템 메뉴", searchPh: "이름·파일명 검색",
    theme: "테마", language: "언어", menu: "메뉴", dark: "어두운 테마", calm: "차분한 테마",
    themes: { "dark-green": "다크그린", navy: "곤색", "dark-gray": "다크그레이", caramel: "카페 카라멜", "light-gray": "연한그레이", slate: "슬레이트 블루" },
    addLabel: "명령어 · 앱 이름 · 경로", addPh: "이름 입력 (예: dolphin)",
    addName: "이름 (선택)", pickProgram: "프로그램 찾기…", pickFolder: "폴더…",
    add: "추가", cancel: "취소", apply: "적용", close: "닫기",
    sizeLabel: "직접 입력 (가로*세로, 1~60)",
    iconTitle: "아이콘 변경", iconPh: "이미지 파일 경로 또는 아이콘 이름",
    pickFile: "파일 선택…", resetIcon: "기본값",
    appsSearchPh: "이름 검색", all: "전체", favorites: "★ 즐겨찾기", clear: "해제",
    addCount: (n) => `추가 (${n})`, count: (n) => `${n}개`,
    groupAll: (n) => `전체 (${n})`,
    groups: {},
    rowAdded: "클릭하면 실행 (dock에 등록됨)", rowNew: "클릭하면 실행, 체크하면 dock에 추가",
    command: "명령어", dropOnly: "파일이나 앱 아이콘만 등록할 수 있습니다",
    iconChange: "아이콘 변경…", iconChangeFor: (name) => `아이콘 변경: ${name}`,
    remove: (name) => `삭제: ${name}`,
    pickAdd: "프로그램·파일 찾아서 추가…", appsAdd: "시스템 앱 메뉴에서 추가…",
    importAll: "설치된 앱 전부 등록", autoIcons: "아이콘 자동 찾기",
    favAdd: "★ 즐겨찾기 앱 등록", showNames: "이름 표시",
    cellSizes: ["작게", "보통", "크게", "아주 크게"],
    cellSize: (now, next) => `칸 크기: ${now} → ${next}`,
    gridSize: (c, r) => `크기: ${c} × ${r}…`,
    themeNext: (now, next) => `🎨 테마: ${now} → ${next}`,
    langToggle: "언어: 한국어 → English",
    autostart: "시작 시 실행", quit: "종료",
    progApps: "시스템 앱 불러오는 중…", progImportAll: "설치된 앱 전부 등록 중…", progAutoIcons: "아이콘 찾는 중…", progFav: "즐겨찾기 앱 등록 중…", progAdd: (n) => `${n}개 등록 중…`, addedDone: (n) => `${n}개 등록 완료`,
  },
};
let lang = "en";
let theme = "caramel";
try {
  if (THEMES.includes(localStorage.getItem("bufflodock-theme"))) theme = localStorage.getItem("bufflodock-theme");
  if (localStorage.getItem("bufflodock-lang") === "ko") lang = "ko";
} catch (e) { /* 캐시가 없어도 설정 파일 값으로 곧 맞춰진다 */ }
const t = (key, ...args) => {
  const v = STR[lang][key] ?? STR.en[key] ?? key;
  return typeof v === "function" ? v(...args) : v;
};
const groupLabel = (g) => STR[lang].groups[g] ?? g;

const grid = document.getElementById("grid");
const menu = document.getElementById("menu");
const toast = document.getElementById("toast");
const form = document.getElementById("add");
const addInput = document.getElementById("add-input");
const addName = document.getElementById("add-name");
let addSlot = 0;
let empty = null; // 빈 곳을 누른 상태: { cell, x, y }
const sizeForm = document.getElementById("size");
const sizeInput = document.getElementById("size-input");
const GRIDS = [[4, 7], [6, 8], [10, 3], [3, 10]];

let view = { cols: 4, rows: 7, cell: 72, show_names: true, theme: "caramel", language: "en", items: [] };
let filter = "";
let hitIndex = 0;
const search = document.getElementById("search");
const searchCount = document.getElementById("search-count");
let press = null; // 누르고 있는 아이콘: { slot, x, y, dragging }
let toastTimer;

function applyPrefs() {
  document.documentElement.dataset.theme = theme;
  document.documentElement.lang = lang;
  try {
    localStorage.setItem("bufflodock-theme", theme);
    localStorage.setItem("bufflodock-lang", lang);
  } catch (e) { /* 무시 */ }
  document.getElementById("handle").title = t("dragMove");
  const appsBtn = document.getElementById("apps-btn");
  appsBtn.title = t("systemMenu");
  document.getElementById("apps-btn-label").textContent = ` ${t("systemMenu")}`;
  search.placeholder = t("searchPh");
  document.getElementById("theme-pick").title = t("theme");
  document.getElementById("lang").title = t("language");
  document.getElementById("menu-btn").title = t("menu");
  document.getElementById("theme-dark").label = t("dark");
  document.getElementById("theme-calm").label = t("calm");
  document.querySelectorAll("#theme option").forEach((o) => { o.textContent = STR[lang].themes[o.value] || o.value; });
  document.getElementById("theme").value = theme;
  document.getElementById("lang").value = lang;
  document.querySelectorAll("[data-i18n]").forEach((el) => { el.textContent = t(el.dataset.i18n); });
  addInput.placeholder = t("addPh");
  document.getElementById("icon-input").placeholder = t("iconPh");
  document.getElementById("apps-search").placeholder = t("appsSearchPh");
  if (document.getElementById("icon").hidden) document.getElementById("icon-title").textContent = t("iconTitle");
  updateAppsCount();
  if (filter !== "") render();
}

async function savePrefs() {
  applyPrefs();
  try {
    await invoke("set_prefs", { theme, language: lang });
  } catch (e) {
    showError(e);
  }
}
document.getElementById("theme").addEventListener("change", (e) => { theme = e.target.value; savePrefs(); });
document.getElementById("lang").addEventListener("change", (e) => { lang = e.target.value; savePrefs(); });

function showError(message, ok = false) {
  toast.className = ok ? "ok" : "";
  toast.textContent = String(message);
  toast.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (toast.hidden = true), 3500);
}

// --- common progress status window: task name, current item, real % or indeterminate ---
function progEnsure() {
  if (document.getElementById("progOverlay")) return;
  const d = document.createElement("div");
  d.id = "progOverlay"; d.hidden = true;
  d.innerHTML = '<div class="prog-card" role="status" aria-live="polite">' +
    '<div class="prog-title" id="progTitle"></div>' +
    '<div class="prog-item" id="progItem"></div>' +
    '<div class="prog-track"><div class="prog-fill indet" id="progFill"></div></div>' +
    '<div class="prog-meta"><span id="progPct"></span><span id="progCount"></span></div></div>';
  document.body.appendChild(d);
}
function progShow(title, item, total) {
  progEnsure();
  document.getElementById("progTitle").textContent = title || "";
  const it = document.getElementById("progItem");
  it.textContent = item || ""; it.title = item || "";
  const fill = document.getElementById("progFill");
  fill.className = "prog-fill indet"; fill.style.width = "";
  document.getElementById("progPct").textContent = "";
  document.getElementById("progCount").textContent = total ? `0 / ${total}` : "";
  document.getElementById("progOverlay").hidden = false;
}
function progUpdate(done, total, item) {
  progEnsure();
  if (item !== undefined) {
    const it = document.getElementById("progItem");
    it.textContent = item || ""; it.title = item || "";
  }
  const fill = document.getElementById("progFill");
  if (total > 0) {
    const pct = Math.min(100, Math.round(done * 100 / total));
    fill.className = "prog-fill"; fill.style.width = pct + "%";
    document.getElementById("progPct").textContent = pct + "%";
    document.getElementById("progCount").textContent = `${done} / ${total}`;
  } else {
    fill.className = "prog-fill indet"; fill.style.width = "";
    document.getElementById("progPct").textContent = "";
    document.getElementById("progCount").textContent = "";
  }
}
function progHide() {
  const d = document.getElementById("progOverlay");
  if (d) d.hidden = true;
}

// 긴 작업: 창을 키워 상태창을 보여주고, 끝나면 원래 크기로 돌린다.
async function progDock(title, item, total, fn) {
  await call("overlay", { open: true });
  progShow(title, item, total);
  try { return await fn(); }
  finally { progHide(); await call("overlay", { open: false }); }
}


async function call(command, args) {
  try {
    await invoke(command, args);
  } catch (e) {
    showError(e);
  }
}

// 저장 후에는 바로 다시 그린다(파일 감시를 기다리지 않는다).
async function change(command, args) {
  await call(command, args);
  await refresh();
}

async function refresh() {
  try {
    view = await invoke("get_view");
  } catch (e) {
    return showError(e);
  }
  // 설정 파일이 기준이다 (CLI로 바꾼 테마·언어도 여기서 반영된다).
  if (THEMES.includes(view.theme)) theme = view.theme;
  if (view.language === "en" || view.language === "ko") lang = view.language;
  applyPrefs();
  document.body.classList.toggle("names", view.show_names);
  document.documentElement.style.setProperty("--cell", `${view.cell}px`);
  document.documentElement.style.setProperty("--lines", view.cell >= 96 ? 3 : 2);
  grid.style.gridTemplateColumns = `repeat(${view.cols}, var(--cell))`;
  render();
}

function itemCell(item) {
  const cell = document.createElement("div");
  cell.className = "cell full";
  cell.dataset.slot = item.slot;
  cell.title = item.name;
  const label = document.createElement("div");
  label.className = "label";
  label.textContent = item.name;
  cell.append(iconElement(item), label);
  return cell;
}

// 검색어가 있으면 일치하는 항목만 앞에서부터 모아 보여준다.
function matchingItems() {
  const q = filter.trim().toLowerCase();
  return view.items.filter((i) => i.name.toLowerCase().includes(q) || i.file.toLowerCase().includes(q));
}

function render() {
  document.body.classList.toggle("searching", filter !== "");
  if (filter !== "") {
    const found = matchingItems();
    hitIndex = Math.min(hitIndex, Math.max(found.length - 1, 0));
    const cells = found.map(itemCell);
    cells[hitIndex]?.classList.add("hit");
    grid.replaceChildren(...cells);
    searchCount.textContent = t("count", found.length);
    return;
  }
  const bySlot = new Map(view.items.map((i) => [i.slot, i]));
  const cells = [];
  for (let slot = 0; slot < view.cols * view.rows; slot++) {
    const item = bySlot.get(slot);
    if (item) {
      cells.push(itemCell(item));
      continue;
    }
    const cell = document.createElement("div");
    cell.className = "cell";
    cell.dataset.slot = slot;
    cells.push(cell);
  }
  grid.replaceChildren(...cells);
}

function letterElement(name) {
  const letter = document.createElement("div");
  letter.className = "letter";
  letter.textContent = [...name][0]?.toUpperCase() ?? "?";
  // 이름마다 다른 색을 줘서 아이콘 없는 항목끼리도 구분되게 한다.
  let hash = 0;
  for (const ch of name) hash = (hash * 31 + ch.codePointAt(0)) % 360;
  letter.style.background = `hsl(${hash} 38% 36%)`;
  return letter;
}

function iconElement(item) {
  if (!item.icon) return letterElement(item.name);
  const img = document.createElement("img");
  img.src = item.icon;
  img.alt = item.name;
  img.onerror = () => img.replaceWith(letterElement(item.name));
  return img;
}

const cellAt = (x, y) => document.elementFromPoint(x, y)?.closest(".cell") ?? null;

function highlight(cell) {
  document.querySelector(".cell.target")?.classList.remove("target");
  cell?.classList.add("target");
}

// 앱 창이 뜨기까지 시간이 걸리므로 클릭을 받았다는 표시를 바로 보여준다.
async function launch(cell, slot) {
  cell.classList.add("launching");
  const timer = setTimeout(() => cell.classList.remove("launching"), 2000);
  try {
    await invoke("launch", { slot });
  } catch (e) {
    clearTimeout(timer);
    cell.classList.remove("launching");
    showError(e);
  }
}

function closePanels() {
  const wasOpen = !menu.hidden || !form.hidden || !sizeForm.hidden || !iconForm.hidden || !appsForm.hidden;
  menu.hidden = form.hidden = sizeForm.hidden = iconForm.hidden = appsForm.hidden = true;
  if (wasOpen) return call("overlay", { open: false });
}

async function applySize(size) {
  try {
    await invoke("set_grid", { size });
  } catch (error) {
    return showError(error);
  }
  closePanels();
  await refresh();
}

async function openSize() {
  await call("overlay", { open: true });
  sizeForm.reset();
  sizeForm.hidden = false;
  sizeInput.value = `${view.cols}*${view.rows}`;
  sizeInput.select();
}

sizeForm.addEventListener("submit", (e) => {
  e.preventDefault();
  applySize(sizeInput.value);
});
document.getElementById("size-cancel").onclick = closePanels;
document.getElementById("presets").append(
  ...GRIDS.map(([cols, rows]) => {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = `${cols} × ${rows}`;
    button.onclick = () => applySize(`${cols}*${rows}`);
    return button;
  }),
);

const appsForm = document.getElementById("apps");
const appsList = document.getElementById("apps-list");
const appsSearch = document.getElementById("apps-search");
const appsGroup = document.getElementById("apps-group");
const appsSubmit = document.getElementById("apps-submit");
let appRows = [];
const iconObserver = new IntersectionObserver((entries) => {
  for (const entry of entries) {
    if (!entry.isIntersecting) continue;
    iconObserver.unobserve(entry.target);
    const row = entry.target;
    invoke("app_icon", { path: row.dataset.path }).then((src) => {
      if (!src) return;
      const img = document.createElement("img");
      img.src = src;
      row.querySelector(".ph")?.replaceWith(img);
    });
  }
}, { root: appsList });

const visibleRows = () => appRows.filter((r) => !r.hidden && !r.classList.contains("done"));
function updateAppsCount() {
  const n = appRows.filter((r) => r.querySelector("input").checked).length;
  appsSubmit.textContent = t("addCount", n);
  appsSubmit.disabled = n === 0;
}

async function openApps() {
  await call("overlay", { open: true });
  let apps;
  progShow(t("progApps"), "");
  try {
    apps = await invoke("list_apps");
  } catch (error) {
    progHide();
    return showError(error);
  }
  progHide();
  appsSearch.value = "";
  // 시스템 앱 메뉴처럼 분류별로 거를 수 있게, 실제 있는 분류만 보여준다.
  const counts = new Map();
  apps.forEach((a) => counts.set(a.group, (counts.get(a.group) ?? 0) + 1));
  const groups = [...counts.keys()].sort((a, b) => (a === "기타") - (b === "기타") || groupLabel(a).localeCompare(groupLabel(b), lang));
  appsGroup.replaceChildren(
    new Option(t("groupAll", apps.length), ""),
    ...groups.map((g) => new Option(`${groupLabel(g)} (${counts.get(g)})`, g)),
  );
  appRows = apps.map((app) => {
    const row = document.createElement("label");
    row.dataset.group = app.group;
    row.dataset.path = app.path;
    row.dataset.favorite = app.favorite ? "1" : "";
    row.dataset.name = app.name.toLowerCase();
    row.classList.toggle("done", app.added);
    const box = document.createElement("input");
    box.type = "checkbox";
    box.disabled = app.added;
    box.onchange = updateAppsCount;
    const ph = document.createElement("div");
    ph.className = "ph";
    const name = document.createElement("span");
    name.textContent = (app.favorite ? "★ " : "") + app.name;
    // 이름·아이콘을 누르면 실행, 체크박스는 dock에 추가할 앱을 고른다.
    row.title = app.added ? t("rowAdded") : t("rowNew");
    row.addEventListener("click", (e) => {
      if (e.target === box) return;
      e.preventDefault();
      launchApp(row);
    });
    row.append(box, ph, name);
    iconObserver.observe(row);
    return row;
  });
  appsList.replaceChildren(...appRows);
  appsForm.hidden = false;
  updateAppsCount();
  appsSearch.focus();
}

async function launchApp(row) {
  try {
    await invoke("launch_app", { path: row.dataset.path });
  } catch (error) {
    return showError(error);
  }
  closePanels();
}

appsSearch.onkeydown = (e) => {
  if (e.key !== "Enter" || e.isComposing) return;
  e.preventDefault();
  const first = appRows.find((r) => !r.hidden);
  if (first && appsSearch.value.trim() !== "") launchApp(first);
};

function filterApps() {
  const q = appsSearch.value.trim().toLowerCase();
  for (const row of appRows) {
    row.hidden = (q !== "" && !row.dataset.name.includes(q)) || (appsGroup.value !== "" && row.dataset.group !== appsGroup.value);
  }
}
appsSearch.oninput = filterApps;
appsGroup.onchange = filterApps;
document.getElementById("apps-all").onclick = () => {
  visibleRows().forEach((r) => (r.querySelector("input").checked = true));
  updateAppsCount();
};
document.getElementById("apps-fav").onclick = () => {
  visibleRows().forEach((r) => (r.querySelector("input").checked = r.dataset.favorite === "1"));
  updateAppsCount();
};
document.getElementById("apps-none").onclick = () => {
  appRows.forEach((r) => (r.querySelector("input").checked = false));
  updateAppsCount();
};
document.getElementById("apps-cancel").onclick = closePanels;
appsForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  const paths = appRows.filter((r) => r.querySelector("input").checked).map((r) => r.dataset.path);
  progShow(t("progAdd", paths.length), paths[0] || "", paths.length);
  try {
    const summary = await invoke("import_apps", { paths });
    progHide();
    closePanels();
    await refresh();
    showError(summary, true);
  } catch (error) {
    progHide();
    showError(error);
  }
});

const iconForm = document.getElementById("icon");
const iconInput = document.getElementById("icon-input");
let iconSlot = 0;

async function openIcon(slot) {
  iconSlot = slot;
  document.getElementById("icon-title").textContent = t("iconChangeFor", grid.children[slot]?.title ?? "");
  await call("overlay", { open: true });
  iconForm.reset();
  iconForm.hidden = false;
  iconInput.focus();
}

async function applyIcon(icon) {
  try {
    await invoke("set_icon", { slot: iconSlot, icon });
  } catch (error) {
    return showError(error);
  }
  closePanels();
  await refresh();
}

iconForm.addEventListener("submit", (e) => {
  e.preventDefault();
  if (iconInput.value.trim()) applyIcon(iconInput.value);
});
document.getElementById("icon-reset").onclick = () => applyIcon("");
document.getElementById("icon-cancel").onclick = closePanels;
document.getElementById("icon-pick").onclick = async () => {
  try {
    const path = await invoke("pick_image");
    if (path) await applyIcon(path);
  } catch (error) {
    showError(error);
  }
};

const addHits = document.getElementById("add-hits");
let hits = [];
let selected = -1;
let searchTimer;
let searchSeq = 0;

function renderHits() {
  addHits.replaceChildren(
    ...hits.map((hit, index) => {
      const button = document.createElement("button");
      button.type = "button";
      button.classList.toggle("sel", index === selected);
      const icon = document.createElement("div");
      icon.className = hit.app ? "ph" : "ph cmd";
      icon.textContent = hit.app ? "" : ">_";
      const name = document.createElement("span");
      name.textContent = hit.app ? hit.name : `${hit.name}  (${t("command")})`;
      button.append(icon, name);
      button.title = hit.target;
      button.onclick = () => submitAdd(hit.target);
      if (hit.app) {
        invoke("app_icon", { path: hit.target }).then((src) => {
          if (!src) return;
          const img = document.createElement("img");
          img.src = src;
          icon.replaceWith(img);
        });
      }
      return button;
    }),
  );
}

addInput.addEventListener("input", () => {
  clearTimeout(searchTimer);
  searchTimer = setTimeout(async () => {
    const seq = ++searchSeq;
    const found = await invoke("search_programs", { query: addInput.value }).catch(() => []);
    if (seq !== searchSeq) return; // 더 최근 입력의 결과만 쓴다
    hits = found;
    selected = -1;
    renderHits();
  }, 120);
});

addInput.addEventListener("keydown", (e) => {
  if ((e.key !== "ArrowDown" && e.key !== "ArrowUp") || !hits.length) return;
  e.preventDefault();
  // 선택 없음(-1)까지 포함해 순환한다.
  const step = e.key === "ArrowDown" ? 1 : -1;
  selected = ((selected + 1 + step + hits.length + 1) % (hits.length + 1)) - 1;
  renderHits();
  addHits.children[selected]?.scrollIntoView({ block: "nearest" });
});

async function openForm(slot) {
  await call("overlay", { open: true });
  addSlot = slot;
  form.reset();
  hits = [];
  selected = -1;
  renderHits();
  form.hidden = false;
  addInput.focus();
}

async function submitAdd(input) {
  try {
    await invoke("add_input", { input, name: addName.value, slot: addSlot });
  } catch (error) {
    return showError(error);
  }
  closePanels();
  await refresh();
}

// 선택 창으로 고른 파일/폴더를 등록한다. slot이 null이면 첫 빈 칸.
async function pickAndAdd(folder, slot) {
  try {
    const paths = await invoke("pick_programs", { folder });
    if (!paths.length) return;
    progShow(t("progAdd", paths.length), paths[0] || "", paths.length);
    try { await invoke("add_paths", { paths, slot }); }
    finally { progHide(); }
    closePanels();
    await refresh();
    showError(t("addedDone", paths.length), true);
    return;
  } catch (error) {
    return showError(error);
  }
}
document.getElementById("add-pick").onclick = () => pickAndAdd(false, addSlot);
document.getElementById("add-pick-dir").onclick = () => pickAndAdd(true, addSlot);

// 후보를 고른 상태에서 Enter면 그 후보를, 아니면 입력한 그대로 등록한다.
form.addEventListener("submit", (e) => {
  e.preventDefault();
  submitAdd(selected >= 0 ? hits[selected].target : addInput.value);
});
document.getElementById("add-cancel").onclick = closePanels;

// 파일/앱을 끌어다 놓아 등록. Linux에서는 좌표가 CSS 픽셀로 온다.
getCurrentWebview().onDragDropEvent(({ payload }) => {
  if (payload.type === "leave") return highlight(null);
  const cell = cellAt(payload.position.x, payload.position.y);
  if (payload.type !== "drop") return highlight(cell);
  highlight(null);
  if (!payload.paths.length) return showError(t("dropOnly"));
  // 이미 등록된 아이콘 위에 이미지를 놓으면 그 이미지로 아이콘을 바꾼다.
  const image = /\.(png|svg|jpe?g|gif|webp|ico)$/i;
  if (cell?.classList.contains("full") && payload.paths.length === 1 && image.test(payload.paths[0])) {
    return change("set_icon", { slot: Number(cell.dataset.slot), icon: payload.paths[0] });
  }
  (async () => {
    try {
      await progDock(t("progAdd", payload.paths.length), payload.paths[0] || "", payload.paths.length,
        () => invoke("add_paths", { paths: payload.paths, slot: cell ? Number(cell.dataset.slot) : null }));
      await refresh();
      showError(t("addedDone", payload.paths.length), true);
    } catch (error) { showError(error); }
  })();
});

// 클릭 = 실행(빈 칸은 입력창), 끌기 = 자리 바꾸기, 빈 곳 끌기 = 창 이동.
document.addEventListener("pointerdown", (e) => {
  empty = null;
  if (e.button !== 0 || e.target.closest("#menu, .panel, #menu-btn, #apps-btn, #search, #theme-pick, #lang")) return;
  if (!menu.hidden) {
    closePanels();
    return;
  }
  const cell = e.target.closest(".cell.full");
  if (cell) {
    press = { slot: Number(cell.dataset.slot), x: e.clientX, y: e.clientY, dragging: false };
  } else if (e.target.closest(".cell")) {
    empty = { cell: e.target.closest(".cell"), x: e.clientX, y: e.clientY };
  } else {
    getCurrentWindow().startDragging().catch(showError);
  }
});

document.addEventListener("pointermove", (e) => {
  if (empty && Math.hypot(e.clientX - empty.x, e.clientY - empty.y) > 6) {
    empty = null;
    getCurrentWindow().startDragging().catch(showError);
  }
  if (!press) return;
  if (Math.hypot(e.clientX - press.x, e.clientY - press.y) > 6) press.dragging = true;
  if (press.dragging) highlight(cellAt(e.clientX, e.clientY));
});

document.addEventListener("pointerup", (e) => {
  if (empty && e.button === 0) {
    const { cell } = empty;
    empty = null;
    if (cellAt(e.clientX, e.clientY) === cell) openForm(Number(cell.dataset.slot));
    return;
  }
  if (!press || e.button !== 0) return;
  const { slot, dragging } = press;
  press = null;
  highlight(null);
  const cell = cellAt(e.clientX, e.clientY);
  if (!cell) return;
  const to = Number(cell.dataset.slot);
  if (dragging && to !== slot && filter === "") change("swap", { from: slot, to });
  else if (!dragging) launch(cell, slot);
});

document.addEventListener("pointercancel", () => {
  press = null;
  empty = null;
  highlight(null);
});

document.addEventListener("contextmenu", (e) => {
  if (e.target.closest("#theme-pick, #lang")) return;
  e.preventDefault();
  openMenu(e.clientX, e.clientY, e.target.closest(".cell.full"));
});

document.getElementById("menu-btn").onclick = (e) => {
  if (!menu.hidden) return closePanels();
  const box = e.currentTarget.getBoundingClientRect();
  openMenu(box.right, box.bottom + 2, null);
};

document.getElementById("apps-btn").onclick = async () => {
  if (!appsForm.hidden) return closePanels();
  await closePanels();
  openApps();
};

const CELL_SIZES = [52, 72, 96, 128];

async function openMenu(x, y, cell) {
  if (!form.hidden || !sizeForm.hidden || !iconForm.hidden || !appsForm.hidden) return;
  const entries = [];
  if (cell) {
    const slot = Number(cell.dataset.slot);
    const open = () => openIcon(slot);
    open.keepSize = true;
    entries.push([t("iconChange"), open]);
    entries.push([t("remove", cell.title), () => change("remove", { slot })]);
  }
  let auto = false;
  try {
    auto = await invoke("autostart_enabled");
    await invoke("overlay", { open: true });
  } catch (error) {
    return showError(error);
  }
  entries.push([t("pickAdd"), () => pickAndAdd(false, null)]);
  const apps = () => openApps();
  apps.keepSize = true;
  entries.push([t("appsAdd"), apps]);
  entries.push([t("importAll"), async () => {
    try {
      showError(await progDock(t("progImportAll"), "", 0, () => invoke("import_all_apps")), true);
    } catch (error) {
      showError(error);
    }
    await refresh();
  }]);
  entries.push([t("autoIcons"), async () => {
    try {
      showError(await progDock(t("progAutoIcons"), "", 0, () => invoke("auto_icons")), true);
    } catch (error) {
      showError(error);
    }
    await refresh();
  }]);
  entries.push([t("favAdd"), async () => {
    try {
      showError(await progDock(t("progFav"), "", 0, () => invoke("import_favorites")), true);
    } catch (error) {
      showError(error);
    }
    await refresh();
  }]);
  entries.push([`${view.show_names ? "☑" : "☐"} ${t("showNames")}`, () => change("set_show_names", { on: !view.show_names })]);
  const at = CELL_SIZES.indexOf(view.cell);
  const next = CELL_SIZES[(at + 1) % CELL_SIZES.length];
  const sizeName = (px) => {
    const i = CELL_SIZES.indexOf(px);
    return i >= 0 ? STR[lang].cellSizes[i] : `${px}px`;
  };
  entries.push([t("cellSize", sizeName(view.cell), sizeName(next)), () => change("set_cell", { px: next })]);
  entries.push([t("gridSize", view.cols, view.rows), openSize]);
  // 좁은 dock에서는 상단 선택이 안 보일 수 있어 메뉴에서도 바꿀 수 있게 둔다.
  const nextTheme = THEMES[(THEMES.indexOf(theme) + 1) % THEMES.length];
  entries.push([t("themeNext", STR[lang].themes[theme], STR[lang].themes[nextTheme]), () => { theme = nextTheme; savePrefs(); }]);
  entries.push([t("langToggle"), () => { lang = lang === "ko" ? "en" : "ko"; savePrefs(); }]);
  entries.push([`${auto ? "☑" : "☐"} ${t("autostart")}`, () => change("set_autostart", { on: !auto })]);
  entries.push([t("quit"), () => call("quit")]);

  menu.replaceChildren(
    ...entries.map(([label, action]) => {
      const button = document.createElement("button");
      button.textContent = label;
      button.onclick = async () => {
        menu.hidden = true;
        // 다른 창을 여는 항목은 키운 크기를 그대로 쓴다.
        if (action !== openSize && !action.keepSize) await call("overlay", { open: false });
        action();
      };
      return button;
    }),
  );
  menu.hidden = false;
  menu.style.left = `${Math.max(4, Math.min(x, innerWidth - menu.offsetWidth - 4))}px`;
  menu.style.top = `${Math.max(4, Math.min(y, innerHeight - menu.offsetHeight - 4))}px`;
}

function setFilter(text) {
  filter = text;
  hitIndex = 0;
  render();
}

function closeSearch() {
  search.value = "";
  search.blur();
  setFilter("");
}

search.addEventListener("input", () => setFilter(search.value));
search.addEventListener("keydown", (e) => {
  const found = matchingItems();
  if (e.key === "Escape") {
    e.preventDefault();
    closeSearch();
  } else if (e.key === "ArrowRight" || e.key === "ArrowDown" || e.key === "ArrowLeft" || e.key === "ArrowUp") {
    e.preventDefault();
    const step = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : -1;
    hitIndex = (hitIndex + step + found.length) % Math.max(found.length, 1);
    render();
    grid.querySelector(".hit")?.scrollIntoView({ block: "nearest", inline: "nearest" });
  } else if (e.key === "Enter" && !e.isComposing) {
    e.preventDefault();
    const hit = found[hitIndex];
    const cell = grid.querySelector(".hit");
    if (hit && cell) launch(cell, hit.slot);
  }
});

document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    if (!menu.hidden || !form.hidden || !sizeForm.hidden || !iconForm.hidden || !appsForm.hidden) closePanels();
    else if (filter !== "" || document.activeElement === search) closeSearch();
    return;
  }
  // 입력창이나 열린 패널이 없을 때 글자를 치면 검색을 시작한다.
  const typing = e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement;
  const panelOpen = !menu.hidden || !form.hidden || !sizeForm.hidden || !iconForm.hidden || !appsForm.hidden;
  if (typing || panelOpen || e.ctrlKey || e.metaKey || e.altKey) {
    if (e.ctrlKey && e.key.toLowerCase() === "f" && !panelOpen) {
      e.preventDefault();
      search.focus();
    }
    return;
  }
  if (e.key.length === 1 || e.key === "Process") {
    search.focus(); // 첫 글자는 입력창으로 들어간다
  }
});

document.documentElement.dataset.theme = theme;
document.documentElement.lang = lang;
listen("config-changed", refresh);
refresh();
