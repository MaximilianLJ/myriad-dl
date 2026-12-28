<script lang="ts">
  import { formats, resolutions } from "./formats";
  let { standard = $bindable(""), quality = $bindable(0), update = $bindable("") }: {
    standard: string; quality: number; update: string;
  } = $props();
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
  let mode = $state("auto");
  let profile = $state("");
  let message = $state("");
  let gpu = $state(true);
  let appFolder = $state(false);
  let installed = $state(false);
  let updating = $state(false);
  async function checkApp(install = false, automatic = false) {
    updating = true;
    try {
      update = await invoke<string | null>("app_update", {install:install ? update : null}) ?? "";
      if (!automatic) message = install ? "Restarting Myriad-DL…" : update ? "Myriad-DL " + update + " is available." : "Myriad-DL is up to date.";
    } catch (reason) { if (!automatic) message = String(reason); }
    finally { updating = false; }
  }
  let speed = $state(0);
  let warning = $state(true);
  let busy = $state(false);
  async function preference(key: string, value: string) {
    try {
      await invoke("preference", {key,value});
      message = key === "gpu" ? "Restart Myriad-DL to apply the GPU setting." : "Saved.";
    } catch (reason) { message = String(reason); }
  }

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
    busy = true;
    try {
      await invoke("session", { mode: next, path });
      mode = next;
      profile = path;
      message = next === "none" ? "Session cleared." : next === "auto" ? "" : "Session enabled for this launch.";
    } catch (reason) { message = String(reason); }
    finally { busy = false; }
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
      await session("auto");
      installed = await invoke<boolean>("installed");
      if (installed) void checkApp(false, true);
      quality = Number(await invoke<string>("preference", {key:"quality"}));
      standard = await invoke<string>("preference", {key:"format"});
      appFolder = await invoke<string>("preference", {key:"app_folder"}) === "on";
      gpu = await invoke<string>("preference", {key:"gpu"}) !== "off";
      warning = await invoke<string>("preference", {key:"warning"}) !== "off";
      speed = Number(await invoke<string>("preference", {key:"speed"}));
    } catch (reason) { message = String(reason); }
  });
</script>

{#if message}<p role="status" class="mb-3">{message}</p>{/if}
{#if installed}
  <div class="flex items-center gap-4 mb-5">
    <button class="choice" disabled={updating} title="Check GitHub releases, including prereleases. Updates install silently and restart Myriad-DL." onclick={() => checkApp()}>
      {updating ? "Checking…" : "Check for app updates"}
    </button>
    {#if update}<button class="choice" disabled={updating} onclick={() => checkApp(true)}>Update to {update} and restart</button>{/if}
  </div>
{/if}
<h1>Downloads</h1>
<label class="flex items-center gap-2 mb-4" title="Save new downloads under Myriad-DL inside the selected destination, before source, account or playlist folders.">
  <input type="checkbox" bind:checked={appFolder} onchange={() => preference("app_folder", appFolder ? "on" : "off")} />
  Create Myriad-DL folder
</label>
<div class="flex flex-wrap gap-5">
<label class="flex items-center gap-2 mb-4" title="Default for compatible yt-dlp downloads. Conversion requires FFmpeg. Audio formats extract the audio track.">
  Default format
  <select class="field" bind:value={standard} onchange={() => preference("format",standard)}>
    <option value="">Original</option>
    {#each formats as format}<option value={format}>{format}</option>{/each}
  </select>
</label>
<label class="flex items-center gap-2 mb-4" title="Prefer the highest available resolution up to this value. If none qualify, use the lowest available.">
  Preferred video quality
  <select class="field" bind:value={quality} onchange={() => preference("quality",String(quality))}>
    <option value={0}>Best available</option>
    {#each resolutions as height}<option value={height}>{height}p</option>{/each}
  </select>
</label>
</div>
<div class="flex flex-wrap gap-5 items-center mb-5">
  <label class="flex items-center gap-2 mb-0" title="Limit each yt-dlp, gallery-dl, aria2 and N_m3u8DL-RE transfer. Set to zero for unlimited speed.">
    Max download speed
    <input class="field w-32" type="number" min="0" max="1000000" step="1" value={speed}
      onchange={event => {
        if (!event.currentTarget.checkValidity()) { event.currentTarget.value = String(speed); return; }
        speed = Number(event.currentTarget.value);
        preference("speed", String(speed));
      }} />
    KiB/s
    <button class="link" aria-pressed={!speed} onclick={() => { speed = 0; preference("speed","0"); }}>Unlimited{speed ? "" : " ✓"}</button>
  </label>
  <label class="flex items-center gap-2 mb-0" title="Ask before downloading a complete channel, account, gallery or playlist.">
    <input type="checkbox" bind:checked={warning} onchange={() => preference("warning", warning ? "on" : "off")} />
    Warn before collection downloads
  </label>
  <label class="flex items-center gap-2 mb-0" title="Use WebView2 hardware acceleration for the Windows interface. Restart to apply.">
    <input type="checkbox" bind:checked={gpu} onchange={() => preference("gpu",gpu ? "on" : "off")} />
    GPU acceleration
  </label>
</div>
<h1>Appearance</h1>
<div class="flex flex-wrap gap-4 items-center mb-5">
  <select aria-label="Theme" title="Choose a light or dark interface" class="field" value={theme.mode}
    onchange={event => save({ ...theme, mode: event.currentTarget.value })}>
    <option value="dark">Dark</option><option value="light">Light</option>
  </select>
  <label class="flex items-center gap-2 mb-0" title="Adjust the tint over the desktop blur.">Background opacity
    <input type="range" min="30" max="100" value={theme.opacity} disabled={!theme.transparent}
      oninput={event => document.documentElement.style.setProperty("--opacity", String(event.currentTarget.valueAsNumber / 100))}
      onchange={event => save({ ...theme, opacity: event.currentTarget.valueAsNumber })} />
    <input class="field w-20" type="number" aria-label="Background opacity percentage" min="30" max="100" step="1"
      value={theme.opacity} disabled={!theme.transparent}
      onchange={event => {
        const input = event.currentTarget;
        if (!input.value || !input.checkValidity()) { input.value = String(theme.opacity); return; }
        save({ ...theme, opacity: input.valueAsNumber });
      }} />%
  </label>
  <label class="flex items-center gap-2 mb-0">
    <input type="checkbox" title="Blur the desktop behind Myriad-DL." checked={theme.transparent}
      onchange={event => save({ ...theme, transparent: event.currentTarget.checked })} /> Acrylic transparency
  </label>
  <label class="choice theme-file" title="Load a JSON theme up to 4 KB.">Import theme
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
  <select class="field" aria-label="Browser" title="For X, retry with Firefox then Chrome when public discovery fails. Choose a browser to use only that browser. The selection lasts for this launch." disabled={busy} value={mode} onchange={async event => {
    const next = event.currentTarget.value;
    if (next === "firefox" && profiles.length === 1) await session(next, profiles[0]);
    else if (next === "auto" || next === "chrome") await session(next);
    else {
      await session("none");
      mode = next;
      if (next === "firefox") message = profiles.length ? "Select a Firefox profile." : "No Firefox profiles found.";
    }
  }}>
    <option value="auto">Automatic (Firefox, then Chrome)</option>
    <option value="none">No browser</option>
    <option value="chrome">Chrome</option>
    <option value="firefox">Firefox</option>
    {#if mode === "file"}<option value="file">Cookie file</option>{/if}
    {#if mode === "instagram"}<option value="instagram">Instaloader</option>{/if}
  </select>
  {#if mode === "firefox"}
    <select class="field" aria-label="Firefox profile" title="Retry sign-in requests using this profile." disabled={busy} value={profile} onchange={event => session("firefox",event.currentTarget.value)}>
      <option value="" disabled>{profiles.length ? "Select profile" : "No profiles found"}</option>
      {#each profiles as path}<option value={path}>{path.split(/[\\/]/).pop()}</option>{/each}
    </select>
  {/if}
  <button class="choice" title="Use a Netscape-format cookie file for this launch." onclick={importCookies}>Import cookie file</button>
  <button class="choice" onclick={instagramSession} title="Select your own trusted Instaloader session file">Use Instaloader session</button>
  <button class="choice" title="Stop using the selected session for new requests." disabled={busy} onclick={() => session("none")}>Clear session</button>
</div>
