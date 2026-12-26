<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { open } from "@tauri-apps/plugin-dialog";

  type Theme = {
    mode: string; opacity: number; transparent: boolean;
    accent?: string; background?: string;
  };
  const defaults: Theme = { mode: "dark", opacity: 80, transparent: true };
  let theme = $state<Theme>({ ...defaults });
  let profiles = $state<string[]>([]);
  let mode = $state("none");
  let profile = $state("");
  let message = $state("");

  async function apply(value: Theme) {
    theme = value;
    const root = document.documentElement;
    root.dataset.mode = value.mode;
    root.style.setProperty("--opacity", String(value.opacity / 100));
    root.style.setProperty("--accent", value.accent ?? "");
    root.style.setProperty("--background", value.background ?? "");
    const acrylic = value.transparent && value.opacity < 100;
    await invoke("backdrop", { transparent: acrylic, dark: value.mode === "dark" });
    root.dataset.acrylic = String(acrylic);
  }

  async function save(value: Theme) {
    try {
      message = "";
      await apply(await invoke<Theme>("theme", { raw: JSON.stringify(value) }));
    } catch (reason) { message = String(reason); }
  }

  async function importTheme(file?: File) {
    if (!file) return;
    if (file.size > 4096) { message = "Theme exceeds 4 KB."; return; }
    try { await save(JSON.parse(await file.text())); }
    catch { message = "Invalid theme JSON."; }
  }

  async function session(next: string, path = "") {
    try {
      await invoke("session", { mode: next, path });
      mode = next;
      profile = path;
      message = next === "none" ? "Session cleared." : "Session enabled for this launch.";
    } catch (reason) { message = String(reason); }
  }

  async function importCookies() {
    const path = await open({ multiple: false, directory: false });
    if (typeof path === "string") await session("file", path);
  }

  async function instagramSession() {
    const path = await open({ multiple: false, directory: false });
    if (typeof path === "string") await session("instagram", path);
  }

  onMount(async () => {
    try {
      const current = await invoke<Theme | null>("theme", { raw: null });
      await apply(current ?? defaults);
      profiles = await invoke<string[]>("profiles");
    } catch (reason) { message = String(reason); }
  });
</script>

{#if message}<p role="status" class="mb-3">{message}</p>{/if}
<h1>Appearance</h1>
<div class="flex flex-wrap gap-4 items-center mb-5">
  <select aria-label="Theme" class="field" value={theme.mode}
    onchange={event => save({ ...theme, mode: event.currentTarget.value })}>
    <option value="dark">Dark</option><option value="light">Light</option>
  </select>
  <label class="flex items-center gap-2 mb-0">Background opacity
    <input type="range" min="30" max="100" value={theme.opacity} disabled={!theme.transparent}
      oninput={event => document.documentElement.style.setProperty("--opacity", String(event.currentTarget.valueAsNumber / 100))}
      onchange={event => save({ ...theme, opacity: event.currentTarget.valueAsNumber })} />
    {theme.opacity}%
  </label>
  <label class="flex items-center gap-2 mb-0">
    <input type="checkbox" checked={theme.transparent}
      onchange={event => save({ ...theme, transparent: event.currentTarget.checked })} /> Acrylic transparency
  </label>
  <label class="choice theme-file">Import theme
    <input class="sr-only" type="file" accept=".json" onchange={event => {
      importTheme(event.currentTarget.files?.[0]);
      event.currentTarget.value = "";
    }} />
  </label>
  {#if theme.accent || theme.background}
    <button class="choice" onclick={() => save({ ...theme, accent: undefined, background: undefined })}>Delete imported theme</button>
  {/if}
  <button class="choice" onclick={() => save({ ...defaults })}>Reset to default</button>
</div>

<h1>Authentication</h1>
<div class="flex flex-wrap items-center gap-2 mb-5">
  <select class="field" aria-label="Browser" value={mode} onchange={event => {
    if (event.currentTarget.value === "firefox") { session("none"); mode = "firefox"; }
    else session("none");
  }}>
    <option value="none">No browser</option>
    <option value="firefox">Firefox</option>
    {#if mode === "file"}<option value="file">Cookie file</option>{/if}
    {#if mode === "instagram"}<option value="instagram">Instaloader</option>{/if}
  </select>
  {#if mode === "firefox"}
    <select class="field" aria-label="Firefox profile" value={profile} onchange={event => session("firefox",event.currentTarget.value)}>
      <option value="" disabled>{profiles.length ? "Select profile" : "No profiles found"}</option>
      {#each profiles as path}<option value={path}>{path.split(/[\\/]/).pop()}</option>{/each}
    </select>
  {/if}
  <button class="choice" onclick={importCookies}>Import cookie file</button>
  <button class="choice" onclick={instagramSession} title="Select your own trusted Instaloader session file">Use Instaloader session</button>
  <button class="choice" onclick={() => session("none")}>Clear session</button>
</div>
