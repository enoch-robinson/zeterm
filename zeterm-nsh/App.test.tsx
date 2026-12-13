import { expect, open as launch, test, type OpenOptions } from "nsh/test";

// These workspace scenarios start after the first-run tour.
function open(entry: string, options: OpenOptions = {}) {
  return launch(entry, { ...options, storage: { welcomeSeenV1: "1", ...options.storage } });
}

test("first launch opens a native tour; closing it leaves the workspace idle and permits replay", async () => {
  const app = await launch(".", { platform: "linux", width: 800, height: 568 });
  expect(app.windowIds()).toContain("welcome");
  await app.window("welcome").pressClose();
  expect(app.storage().welcomeSeenV1).toBe("1");
  expect(app.windowIds()).not.toContain("welcome");
  await app.waitFor("Open local shell");
  await app.keyboard.press("mod+shift+p");
  await app.type("label:Search actions", "welcome");
  await app.press("Welcome to Zeterm");
  expect(app.windowIds()).toContain("welcome");
});

test("Chinese labels expose the actual system appearance and terminal action", async () => {
  const app = await open(".", { locale: "zh-CN", colorScheme: "dark", width: 800, height: 568 });
  expect(app.texts()).toContain("就绪");
  expect(app.accessibility("id:system")?.name).toBe("跟随系统 · 深色");
  expect(app.accessibility("id:local-session")?.name).toBe("打开本地终端");
});

test("status and controls survive resizing a desktop window", async () => {
  const app = await open(".", { platform: "linux", width: 1040, height: 680 });
  for (const width of [1040, 800, 840, 1440]) {
    await app.setViewport(width, 680);
    expect(app.texts()).toContain("Ready");
    expect(app.texts()).toContain("Open local shell");
    expect(app.accessibility("id:system")?.name).toBe("System · light");
  }
});

test("the minimum desktop viewport keeps the session status visible", async () => {
  const app = await open(".", { platform: "linux", width: 800, height: 568, colorScheme: "dark" });
  expect(app.texts()).toContain("Ready");
  expect(app.accessibility("id:system")?.name).toBe("System · dark");
  await app.press("id:light");
  expect(app.storage().appearance).toBe("light");
  await app.press("id:system");
  expect(app.accessibility("id:system")?.name).toBe("System · dark");
  expect(app.storage().appearance).toBe("system");
});

test("saved appearance takes priority and arrows move between choices", async () => {
  const app = await open(".", {
    platform: "macos",
    storage: { appearance: "dark" },
    colorScheme: "light",
    reducedMotion: true,
  });
  expect(app.accessibility("id:dark")?.checked).toBe("true");
  await app.keyboard.press("tab"); // Home
  await app.keyboard.press("tab"); // Assets
  await app.keyboard.press("tab"); // Activity
  await app.keyboard.press("tab"); // Quick open
  await app.keyboard.press("tab"); // Appearance
  await app.keyboard.press("left");
  expect(app.storage().appearance).toBe("light");
  await app.keyboard.press("right");
  expect(app.storage().appearance).toBe("dark");
});

test("quick open filters actions, clears a miss and applies the selected appearance", async () => {
  const app = await open(".", { platform: "linux", width: 800, height: 680, reducedMotion: true });
  await app.keyboard.press("mod+shift+p");
  await app.waitFor("Use dark appearance");
  await app.type("label:Search actions", "zzzz");
  await app.waitFor("No matching actions");
  await app.keyboard.press("escape");
  await app.waitFor("Follow system appearance");
  await app.type("label:Search actions", "dark");
  await app.keyboard.press("enter");
  expect(app.storage().appearance).toBe("dark");
  expect(app.accessibility("id:dark")?.checked).toBe("true");
  expect(app.texts()).not.toContain("Use dark appearance");
});

test("the toolbar opens localized actions and restores the selected policy", async () => {
  const app = await open(".", { platform: "linux", locale: "zh-CN", width: 800, height: 568 });
  await app.press("id:quick-open");
  await app.waitFor("使用浅色外观");
  await app.press("使用浅色外观");
  expect(app.storage().appearance).toBe("light");
  await app.press("id:quick-open");
  await app.press("跟随系统外观");
  expect(app.storage().appearance).toBe("system");
  await app.press("id:quick-open");
  await app.press("id:dismiss-quick-open");
  expect(app.texts()).not.toContain("使用浅色外观");
});

test("terminal zoom honors stored bounds and resets independently of appearance", async () => {
  const app = await open(".", {
    platform: "linux", storage: { terminalFontSize: "31", appearance: "dark" }
  });
  await app.keyboard.press("ctrl+=");
  await app.keyboard.press("ctrl+shift+=");
  expect(app.storage().terminalFontSize).toBe("32");
  await app.keyboard.press("ctrl+-");
  expect(app.storage().terminalFontSize).toBe("31");
  await app.press("id:quick-open");
  await app.type("label:Search actions", "reset");
  await app.keyboard.press("enter");
  expect(app.storage().terminalFontSize).toBe("14");
  expect(app.storage().appearance).toBe("dark");
});

test("invalid font preferences fall back and localized zoom actions persist", async () => {
  const app = await open(".", {
    platform: "macos", locale: "zh-CN", storage: { terminalFontSize: "999" }
  });
  await app.press("id:quick-open");
  await app.press("减小字号 · 13 pt");
  expect(app.storage().terminalFontSize).toBe("13");
  await app.press("id:quick-open");
  await app.press("增大字号 · 14 pt");
  expect(app.storage().terminalFontSize).toBe("14");
  for (let i = 0; i < 6; i++) await app.keyboard.press("mod+-");
  expect(app.storage().terminalFontSize).toBe("10");
  await app.keyboard.press("mod+0");
  expect(app.storage().terminalFontSize).toBe("14");
});

test("guide keeps disclosures attached to the concept across density and sort changes", async () => {
  const app = await open(".", { platform: "linux", width: 800, height: 680, reducedMotion: true });
  await app.keyboard.press("mod+shift+p");
  await app.type("label:Search actions", "guide");
  await app.keyboard.press("enter");
  await app.waitFor("Standard");
  await app.press("label:Comments");
  const detail = "Discussion shared with people who can access this item.";
  await app.waitFor(detail);
  await app.press("Standard");
  await app.waitFor("Compact");
  expect(app.texts()).not.toContain("评论");
  await app.press("A–Z");
  await app.waitFor("Z–A");
  const rows = app.texts();
  expect(rows.indexOf("Workspace") < rows.indexOf("Vault")).toBe(true);
  expect(rows[rows.indexOf("Comments") + 1]).toBe(detail);
  await app.keyboard.press("escape");
  expect(app.texts()).not.toContain("Compact");
  await app.press("id:quick-open");
  await app.waitFor("Open local shell");
});

test("workspace filters one local asset and keeps favorites separate from recent sessions", async () => {
  const app = await open(".", { platform: "linux", width: 800, height: 568, reducedMotion: true });
  await app.keyboard.press("mod+shift+b");
  await app.waitFor("All assets");
  await app.press("Favorites");
  await app.waitFor("No favorites");
  await app.press("All assets");
  await app.press("id:favorite-local");
  expect(app.storage().favoriteLocalShell).toBe("1");
  await app.press("Favorites");
  await app.waitFor("Remove favorite");
  await app.press("Recent");
  await app.waitFor("No recent sessions");
  await app.keyboard.press("escape");
  await app.press("id:pulse");
  await app.waitFor("This computer");
  await app.press("id:dismiss-panel");
  expect(app.texts()).not.toContain("This computer");
});

test("saved local asset flags restore without starting a process", async () => {
  const app = await open(".", { platform: "linux", width: 800, height: 568, locale: "zh-CN",
    colorScheme: "dark", storage: { favoriteLocalShell: "1", recentLocalShell: "1" } });
  await app.press("id:assets");
  await app.press("最近使用");
  await app.waitFor("取消收藏");
  await app.press("收藏");
  await app.press("取消收藏");
  await app.waitFor("暂无收藏");
  expect(app.storage().favoriteLocalShell).toBe("0");
  await app.keyboard.press("escape");
  expect(app.texts()).toContain("就绪");
});

test("title bar preference is saved from the workspace settings button", async () => {
  const app = await open(".", { platform: "linux", width: 1040, height: 680, reducedMotion: true });
  await app.press("id:workspace-settings");
  await app.waitFor("Title bar · after restart");
  await app.press("id:window-chrome");
  await app.press("System");
  expect(app.storage().nativeTitleBar).toBe("1");
});

test("settings share toolbar preferences and restore the pinned collection after resizing", async () => {
  const app = await open(".", { platform: "linux", width: 1440, height: 720, reducedMotion: true });
  await app.keyboard.press("mod+,");
  await app.waitFor("Terminal font size");
  await app.press("id:settings-dark");
  expect(app.storage().appearance).toBe("dark");
  await app.press("id:larger");
  await app.waitFor("15 pt");
  await app.press("id:smaller");
  await app.waitFor("14 pt");
  await app.press("id:smaller");
  await app.press("id:reset-size");
  expect(app.storage().terminalFontSize).toBe("14");
  await app.press("id:pin-assets");
  expect(app.storage().pinAssets).toBe("1");
  await app.keyboard.press("escape");
  await app.waitFor("All assets");
  await app.press("Favorites");
  await app.waitFor("No favorites");
  await app.setViewport(800, 568);
  expect(app.texts()).not.toContain("All assets");
  await app.keyboard.press("mod+,");
  await app.waitFor("The sidebar will return when 80 columns fit.");
  await app.press("id:dismiss-panel");
  await app.setViewport(1440, 720);
  await app.waitFor("All assets");
  await app.press("id:assets");
  expect(app.storage().pinAssets).toBe("0");
  expect(app.texts()).not.toContain("All assets");
});

test("quick open routes to localized settings with the saved sidebar policy", async () => {
  const app = await open(".", { platform: "linux", width: 1440, height: 720,
    locale: "zh-CN", storage: { pinAssets: "1" } });
  await app.waitFor("全部资产");
  await app.press("id:quick-open");
  await app.type("label:搜索操作", "settings");
  await app.keyboard.press("enter");
  await app.waitFor("资产侧栏");
  await app.press("取消固定");
  await app.press("id:settings-light");
  await app.press("id:settings-system");
  await app.keyboard.press("escape");
  expect(app.storage().pinAssets).toBe("0");
  expect(app.storage().appearance).toBe("system");
  expect(app.texts()).not.toContain("全部资产");
});

test("new tab is searchable and workspace shortcuts cannot bypass an open panel", async () => {
  const app = await open(".", { platform: "linux", width: 800, height: 568, reducedMotion: true });
  await app.press("id:quick-open");
  await app.type("label:Search actions", "new tab");
  await app.waitFor("New terminal tab");
  await app.keyboard.press("mod+shift+t");
  expect(app.texts()).toContain("New terminal tab");
  await app.press("id:dismiss-quick-open");
  await app.press("id:assets");
  await app.keyboard.press("mod+shift+t");
  expect(app.texts()).toContain("All assets");
  await app.keyboard.press("escape");
  expect(app.texts()).toContain("Ready");
});

test("restoring local geometry waits for explicit launch and forgets removed panes", async () => {
  const layout = { ids: [1, 3], selected: 3, groups: [
    { Cut: { id: 3, axis: "Horizontal", ratio: 0.625, children: [{ Leaf: 1 }, { Leaf: 3 }] } }
  ] };
  const app = await open(".", { platform: "linux", width: 1040, height: 680,
    reducedMotion: true, storage: { localLayoutV1: JSON.stringify(layout) } });
  await app.waitFor("Local 3");
  expect(app.texts().filter(t => t === "Open shell").length).toBe(2);
  expect(app.texts()).toContain("Ready");
  await app.keyboard.press("ctrl+tab");
  expect(JSON.parse(app.storage().localLayoutV1).selected).toBe(1);
  await app.press("id:remove-tab");
  expect(app.texts()).not.toContain("Local 1");
  expect(app.texts()).toContain("Local 3");
  expect(app.storage().localLayoutV1).toBe(undefined);
});

test("renaming and pinning survive restart without starting a shell", async () => {
  const layout = { ids: [1, 2], selected: 2, groups: [] };
  const app = await open(".", { platform: "linux", reducedMotion: true,
    storage: { localLayoutV1: JSON.stringify(layout) } });
  const command = async (name: string) => {
    await app.press("id:quick-open");
    await app.type("label:Search actions", name);
    await app.keyboard.press("enter");
  };
  await command("Rename tab");
  await app.type("id:tab-name", "Build logs");
  await app.press("id:apply-tab-name");
  await command("Rename tab");
  await app.type("id:tab-name", "Draft");
  await app.keyboard.press("escape");
  expect(app.accessibility("id:tab-name")).toBe(null);
  await command("Pin tab");
  const localLayoutV1 = app.storage().localLayoutV1;
  expect(JSON.parse(localLayoutV1)).toEqual({
    ...layout, ids: [2, 1], names: { "2": "Build logs" }, pinned: 1
  });
  const restored = await open(".", { platform: "linux", reducedMotion: true, storage: { localLayoutV1 } });
  await restored.waitFor("Build logs");
  expect(restored.accessibility("id:tab-2")?.name).toContain("Pinned");
  expect(restored.texts()).toContain("Open shell");
  await restored.press("id:tab-1");
  await restored.press("id:remove-tab");
  expect(JSON.parse(restored.storage().localLayoutV1).ids).toEqual([2]);
  await restored.press("id:remove-tab");
  expect(restored.storage().localLayoutV1).toBe(undefined);
});

test("closing a split selects its sibling and reopens only a dormant local tab", async () => {
  const layout = { ids: [2, 1, 3], selected: 2, names: { "2": "Build logs" }, pinned: 1,
    groups: [{ Cut: { id: 2, axis: "Horizontal", ratio: 0.625, children: [
      { Leaf: 1 }, { Cut: { id: 3, axis: "Vertical", ratio: 0.5, children: [{ Leaf: 2 }, { Leaf: 3 }] } }
    ] } }] };
  const app = await open(".", { platform: "linux", reducedMotion: true,
    storage: { localLayoutV1: JSON.stringify(layout) } });
  await app.keyboard.press("mod+shift+w");
  const remaining = { ids: [1, 3], selected: 3, groups: [
    { Cut: { id: 2, axis: "Horizontal", ratio: 0.625, children: [{ Leaf: 1 }, { Leaf: 3 }] } }
  ] };
  expect(JSON.parse(app.storage().localLayoutV1)).toEqual(remaining);
  await app.press("id:quick-open");
  await app.type("label:Search actions", "reopen");
  await app.keyboard.press("enter");
  await app.waitFor("id:open-pane-4");
  expect(JSON.parse(app.storage().localLayoutV1)).toEqual({
    ...remaining, ids: [4, 1, 3], selected: 4, names: { "4": "Build logs" }, pinned: 1
  });
  expect(app.accessibility("id:tab-4")?.name).toContain("Pinned");
});

test("focus mode restores the split and keeps the saved geometry intact", async () => {
  const layout = { ids: [1, 2], selected: 2, groups: [
    { Cut: { id: 2, axis: "Horizontal", ratio: 0.625, children: [{ Leaf: 1 }, { Leaf: 2 }] } }
  ] };
  const app = await open(".", { platform: "linux", width: 1040, height: 680, reducedMotion: true,
    storage: { localLayoutV1: JSON.stringify(layout) } });
  await app.press("id:focus-pane");
  expect(app.accessibility("id:focus-pane")?.name).toBe("Exit focus mode");
  expect(app.accessibility("id:tab-1")).toBe(null);
  await app.keyboard.press("mod+shift+enter");
  await app.waitFor("id:tab-1");
  expect(JSON.parse(app.storage().localLayoutV1)).toEqual(layout);
});

test("overflow navigation wraps across dormant tabs without launching a shell", async () => {
  const ids = Array.from({ length: 16 }, (_, i) => i + 1);
  const app = await open(".", { platform: "linux", width: 800, height: 568, reducedMotion: true,
    storage: { localLayoutV1: JSON.stringify({ ids, selected: 16, groups: [] }) } });
  await app.press("label:Next tab");
  expect(JSON.parse(app.storage().localLayoutV1).selected).toBe(1);
  await app.press("label:Previous tab");
  expect(JSON.parse(app.storage().localLayoutV1).selected).toBe(16);
  expect(app.texts()).toContain("Ready");
});

test("a corrupt layout opens the workspace without rewriting the stored snapshot", async () => {
  const localLayoutV1 = '{"ids":[2,2],"selected":2,"groups":[]}';
  const app = await open(".", { platform: "linux", storage: { localLayoutV1 } });
  await app.waitFor("Local workspace");
  expect(app.texts()).not.toContain("Open shell");
  expect(app.storage().localLayoutV1).toBe(localLayoutV1);
});

test("Pulse selects a dormant pane without launching it and Escape preserves selection", async () => {
  const app = await open(".", { platform: "linux", width: 800, height: 568,
    reducedMotion: true, storage: { localLayoutV1: JSON.stringify({ ids: [1, 3], selected: 3, groups: [] }) } });
  await app.press("id:pulse");
  await app.waitFor("Not started");
  expect(app.texts().filter(t => t === "Not started").length).toBe(2);
  await app.press("id:activity-1");
  expect(JSON.parse(app.storage().localLayoutV1).selected).toBe(1);
  expect(app.texts()).not.toContain("Not started");
  await app.keyboard.press("ctrl+shift+i");
  await app.waitFor("Not started");
  await app.keyboard.press("escape");
  expect(JSON.parse(app.storage().localLayoutV1).selected).toBe(1);
  expect(app.texts()).toContain("Ready");
});

test("vault entry, validation and cancellation never persist a draft", async () => {
  const app = await open(".", { platform: "linux", width: 800, height: 568, reducedMotion: true });
  await app.press("id:assets");
  await app.press("id:asset-vault");
  await app.waitFor("Unlock with keychain");
  await app.press("id:vault-create");
  await app.press("id:vault-submit");
  await app.waitFor("Enter at least 12 characters.");
  await app.type("id:vault-pass", "synthetic-only-draft");
  await app.press("id:vault-submit");
  await app.waitFor("Passphrases do not match.");
  await app.press("id:vault-back");
  await app.press("id:vault-restore");
  await app.waitFor("Restore as new vault");
  await app.keyboard.press("escape");
  expect(app.texts()).not.toContain("Restore as new vault");
  expect(JSON.stringify(app.storage()).includes("synthetic-only")).toBe(false);
});

for (const platform of ["linux", "macos", "windows"] as const) {
  test(`${platform}: space navigation preserves dormant panes and the return target`, async () => {
    const localLayoutV1 = JSON.stringify({ ids: [1, 3], selected: 3, groups: [
      { Cut: { id: 3, axis: "Horizontal", ratio: 0.625, children: [{ Leaf: 1 }, { Leaf: 3 }] } }
    ] });
    const app = await open(".", { platform, width: 800, height: 568,
      reducedMotion: true, storage: { localLayoutV1 } });
    await app.keyboard.press("mod+shift+h");
    await app.waitFor("Continue working");
    await app.press("id:home-workspace");
    expect(app.texts().filter(t => t === "Open shell").length).toBe(2);
    for (const target of ["assets", "files", "settings"]) {
      await app.press("id:home");
      await app.press(`id:home-${target}`);
      if (target === "files") {
        await app.waitFor("SFTP sessions");
        await app.press("id:files-connect");
      }
      await app.waitFor(target === "settings" ? "Terminal font size" : "Unlock or create a vault to manage hosts.");
      expect(app.accessibility("id:dismiss-panel")?.name).toBe("Return to workspace: Local 3");
      if (target === "settings") await app.press("id:dismiss-panel");
      else await app.keyboard.press("escape");
      expect(app.texts()).not.toContain("Continue working");
    }
    expect(app.storage().localLayoutV1).toBe(localLayoutV1);
    expect(app.texts().filter(t => t === "Open shell").length).toBe(2);
  });
}

test("the floating rail routes between assets, settings and files without keeping a vault draft", async () => {
  const app = await open(".", { platform: "linux", width: 1040, height: 680, reducedMotion: true });
  await app.press("id:home");
  await app.press("id:home-assets");
  await app.press("id:library-groups");
  await app.waitFor("Unlock or create a vault to manage groups.");
  await app.type("id:vault-pass", "sample-draft");
  await app.press("id:home-settings");
  await app.type("id:settings-search", "font");
  await app.waitFor("Terminal font size");
  await app.press("id:home-files");
  await app.waitFor("Show dotfiles");
  await app.press("id:local-hidden");
  await app.waitFor("Hide dotfiles");
  await app.press("id:rail-home");
  await app.press("id:home-connect");
  await app.waitFor("Unlock or create a vault to manage hosts.");
  await app.press("id:home-workspace");
  expect(app.texts()).toContain("Ready");
  expect(JSON.stringify(app.storage())).not.toContain("sample-draft");
});

test("Quick connect validates before review and discards the target when leaving Home", async () => {
  const app = await open(".", { platform: "linux", width: 800, height: 568, reducedMotion: true });
  await app.press("id:home");
  await app.type("id:quick-address", "dev@host:65536");
  await app.press("id:quick-next");
  await app.waitFor("Use a port from 1 to 65535. For IPv6, use [address]:port.");
  await app.press("id:home-assets");
  await app.press("id:rail-home");
  await app.type("id:quick-address", "ssh://dev@[::1]");
  await app.press("id:quick-next");
  await app.waitFor("dev@[::1]:22");
  await app.press("id:ssh-back");
  await app.press("id:quick-next");
  await app.waitFor("dev@[::1]:22");
  await app.press("id:home-workspace");
  expect(app.texts()).toContain("Ready");
  expect(JSON.stringify(app.storage())).not.toContain("dev@");
});
