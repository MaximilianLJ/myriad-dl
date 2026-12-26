<script lang="ts">
  import { onMount } from "svelte";
  import Preferences from "./Preferences.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { downloadDir } from "@tauri-apps/api/path";
  import { open } from "@tauri-apps/plugin-dialog";
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import {
    ArrowDownToLine, Check, CircleCheck, FolderOpen, History, Layers,
    Link2, LoaderCircle, Settings, UserRound, X
  } from "@lucide/svelte";
  const logo = new URL("../app-icon.png", import.meta.url).href;

  type Source = {
    url: string; engine: string; title: string; site: string;
    account: string | null; total: number | null; types: string[];
    dated: boolean; heights: number[];
  };
  type Options = {
    directory: string; subfolder: boolean; types: string[];
    format: string; height: number | null; after: string; before: string;
  };
  type Draft = { source: Source; override?: Options };
  type Job = {
    id: number; status: string; title: string; total: number | null;
    completed: number; file: string; transfer: number | null;
    retryable: boolean;
  };

  const pages = [
    { name: "Download", icon: ArrowDownToLine },
    { name: "History", icon: History },
    { name: "Settings", icon: Settings },
  ];
  type Package = {
    name: string; description: string; license: string;
    version: string | null; planned: boolean; installable: boolean;
  };
  let page = $state("Download");
  type Entry = {
    id: number; path: string; title: string; account: string | null;
    size: number; duration: number | null; saved: number;
  };
  let history = $state<Entry[]>([]);
  let newest = $state(true);
  let player = $state("");
  let players = $state<string[]>([]);
  let feedback = $state("");

  async function navigate(name: string) {
    page = name;
    feedback = "";
    try {
      if (page === "History") history = await invoke<Entry[]>("history_list");
      if (page === "Settings") player = await invoke<string>("player", { value: null });
    } catch (reason) { feedback = String(reason); }
  }

  function thumbnail(node: HTMLImageElement, id: number) {
    let url = "";
    const observer = new IntersectionObserver(async ([entry]) => {
      if (!entry.isIntersecting) return;
      observer.disconnect();
      const bytes = await invoke<number[] | null>("preview", { id });
      if (bytes && node.isConnected) {
        url = URL.createObjectURL(new Blob([new Uint8Array(bytes)]));
        node.src = url;
      }
    });
    observer.observe(node);
    return () => { observer.disconnect(); URL.revokeObjectURL(url); };
  }

  async function fileAction(entry: Entry, action: string) {
    try {
      feedback = "";
      if (action === "copy") {
        await writeText(entry.path);
        feedback = "Path copied";
      } else await invoke("media", { id: entry.id, reveal: action === "reveal" });
    } catch (reason) { feedback = String(reason); }
  }

  async function choosePlayer(value: string) {
    try { player = await invoke<string>("player", { value }); }
    catch (reason) { feedback = String(reason); }
  }

  async function browsePlayer() {
    const path = await open({ multiple: false, directory: false });
    if (typeof path === "string") await choosePlayer(path);
  }
  let url = $state("");
  let batch = $state<Options>({ directory: "", subfolder: true, types: [], format: "", height: null, after: "", before: "" });
  let drafts = $state<Draft[]>([]);
  let current = $state(-1);
  let tools = $state<Package[]>([]);
  const source = $derived(drafts[current]?.source ?? (drafts.length === 1 ? drafts[0].source : undefined));
  const options = $derived(drafts[current]?.override ?? batch);
  const choices = $derived(source?.types ?? [...new Set(drafts.flatMap(d => d.source.types))]);
  const audio = $derived(options.types.length === 1 && options.types[0] === "Audio");
  const ffmpeg = $derived(tools.find(t => t.name === "FFmpeg"));
  const formats = $derived(source?.engine === "yt-dlp" && ffmpeg?.version
    ? audio || !source.types.includes("Videos") ? ["MP3", "M4A"] : ["MP4", "WebM"] : []);
  let search = $state("");
  let installing = $state("");
  let installError = $state("");
  let jobs = $state<Job[]>([]);
  let error = $state("");
  let scanning = $state(false);
  let submitting = $state(false);
  let revision = 0;
  let timer: ReturnType<typeof setTimeout>;
  const activeJobs = $derived(jobs.filter(job => ["Complete", "Downloading", "Queued"].includes(job.status)));
  const completed = $derived(activeJobs.reduce((sum, job) => sum + job.completed, 0));
  const total = $derived(activeJobs.every(job => job.total !== null)
    ? activeJobs.reduce((sum, job) => sum + (job.total ?? 0), 0) : null);

  onMount(() => {
    downloadDir().then(path => { if (!batch.directory) batch.directory = path; }).catch(() => {});
    checkTools();
    const refresh = setInterval(async () => {
      try { jobs = await invoke<Job[]>("jobs"); }
      catch (reason) { error = String(reason); }
    }, 400);
    return () => { clearInterval(refresh); clearTimeout(timer); };
  });

  async function checkTools() {
    try { tools = await invoke<Package[]>("tools"); }
    catch (reason) { installError = String(reason); }
  }

  async function install(name: string) {
    installing = name;
    installError = "";
    try {
      await invoke("install", { name: name.toLowerCase() });
      await checkTools();
    } catch (reason) { installError = String(reason); }
    finally { installing = ""; }
  }

  function detect(value: string) {
    const probe = ++revision;
    clearTimeout(timer);
    url = value;
    error = "";
    scanning = !!url.trim();
    if (!scanning) return;
    timer = setTimeout(async () => {
      try {
        const result = await invoke<Source>("analyze", { url: value.trim() });
        if (revision === probe) {
          if (!drafts.some(d => d.source.url === result.url)) {
            if (drafts.length === 1 && (batch.format || batch.height || batch.before || batch.after)) {
              drafts[0].override ??= { ...batch };
              batch.format = batch.before = batch.after = "";
              batch.height = null;
            }
            drafts.push({ source: result });
          }
          url = "";
          if (drafts.length > 1) current = -1;
          search = "";
        }
      } catch (reason) {
        if (revision === probe) error = String(reason);
      } finally {
        if (revision === probe) scanning = false;
      }
    }, 450);
  }

  function selected(type: string) {
    return type === "All" ? !options.types.length : options.types.includes(type);
  }

  function select(type: string) {
    if (type === "All") options.types = [];
    else if (options.types.includes(type)) options.types = options.types.filter(item => item !== type);
    else options.types = [...options.types, type];
    options.format = "";
    search = "";
    options.height = null;
  }

  async function browse() {
    try {
      const result = await open({ directory: true, multiple: false });
      if (typeof result === "string") options.directory = result;
    } catch (reason) { error = String(reason); }
  }

  async function submit() {
    submitting = true;
    try {
      while (drafts.length) {
        const draft = drafts[0];
        const settings = draft.override ?? batch;
        const types = settings.types.filter(t => draft.source.types.includes(t));
        if (!settings.types.length || types.length) {
          await invoke("enqueue", { request: { source: draft.source, ...settings, types } });
        }
        drafts.shift();
        current = -1;
      }
      batch.types = [];
      batch.format = batch.before = batch.after = "";
      batch.height = null;
      search = "";
      detect("");
      jobs = await invoke<Job[]>("jobs");
    } catch (reason) { error = String(reason); }
    finally { submitting = false; }
  }

  async function control(action: string, id = 0) {
    try { await invoke("control", { action, id }); }
    catch (reason) { error = String(reason); }
  }
</script>

<header class="flex items-center">
  <div class="brand flex items-center gap-3"><img src={logo} alt="" width="32" /> Myriad-DL</div>
  <nav class="flex gap-1">
    {#each pages as item}
      <button class={{ active: page === item.name }} onclick={() => navigate(item.name)}>
        <item.icon size={17} />{item.name}
      </button>
    {/each}
  </nav>
</header>

<main>
  {#if page === "Download"}
    <section class="workspace">
      <h1>Download</h1>
      {#each drafts as draft, index}
        <div class="flex items-center gap-2">
          <button class={["preview", "min-w-0 flex-1 text-left", { active: current === index }]}
            onclick={() => { current = index; search = ""; draft.override ??= { ...batch, types: batch.types.filter(t => draft.source.types.includes(t)) }; }}>
            <div class="min-w-0 flex-1">
              <strong class="block truncate">{draft.source.title}</strong>
              <div class="details flex items-center gap-2">
                {#if draft.source.account}<UserRound size={14} /><span class="truncate">{draft.source.account}</span> · {/if}
                {draft.source.site} · {draft.source.engine === "twitch-downloader-cli" ? "TwitchDownloaderCLI" : draft.source.engine}
              </div>
            </div>
            <span class="ready"><CircleCheck size={16}/> {draft.override ? "Custom" : ["patreon-dl", "instaloader", "spotdl"].includes(draft.source.engine) ? "Detected" : "Ready"}</span>
          </button>
          <button aria-label="Remove source" onclick={() => { drafts.splice(index, 1); current = -1; search = ""; }}><X size={16}/></button>
        </div>
      {/each}
      <label for="url">Source URL</label>
      <div class={["field", { subdued: drafts.length && !url }]}>
        <Link2 size={19} />
        <input id="url" value={url} oninput={event => detect(event.currentTarget.value)}
          disabled={submitting} placeholder="Paste a link to a video, gallery or channel" />
        {#if url}
          <button aria-label="Clear URL" onclick={() => detect("")}><X size={17}/></button>
        {/if}
      </div>
      <div class="preview" aria-live="polite">
        {#if scanning}
          <LoaderCircle class="animate-spin" size={18} /> Analyzing source…
        {:else if error}
          <span class="error">{error}</span>
        {:else if current >= 0}
          <button class="link" onclick={() => { drafts[current].override = undefined; current = -1; search = ""; }}>Use batch settings</button>
          <button class="link" onclick={() => { current = -1; search = ""; }}>Edit batch</button>
        {:else if drafts.length}
          <strong>Batch settings</strong>
        {:else}
          <span>Source details will appear here.</span>
        {/if}
      </div>
      <h2>Media type</h2>
      <div class="flex flex-wrap gap-2">
        {#each ["All", ...choices] as type}
          <button class={["choice", { active: selected(type) }]} aria-pressed={selected(type)} disabled={!drafts.length} onclick={() => select(type)}>
            {#if selected(type)}<Check size={15}/>{/if}{type}
          </button>
        {/each}
      </div>
      {#if source?.engine === "yt-dlp"}
        {#if formats.length}
          <label for="format" class="mt-4">Format</label>
          <div class="field">
            <input id="format" list="formats" placeholder="Original" value={search || options.format}
              oninput={event => { search = event.currentTarget.value; options.format = formats.includes(search) ? search : ""; }} />
            <datalist id="formats"><option value="Original"></option>
              {#each formats as format}<option value={format}></option>{/each}
            </datalist>
          </div>
        {:else if ffmpeg?.installable}
          <button class="link" onclick={() => install("FFmpeg")} disabled={!!installing}>
            {installing ? "Installing…" : "Install FFmpeg for conversion"}
          </button>
        {/if}
        {#if !audio && source.heights.length}
          <label for="quality">Quality</label>
          <select class="field w-full" id="quality" bind:value={options.height}>
            <option value={null}>Best available</option>
            {#each source.heights as height}<option value={height}>{height}p</option>{/each}
          </select>
        {/if}
        {#if source.dated}
          <div class="flex gap-3 mt-4">
            <label>Date after<input class="field" type="date" bind:value={options.after}/></label>
            <label>Date before<input class="field" type="date" bind:value={options.before}/></label>
          </div>
        {/if}
      {/if}
      <label for="destination">Destination</label>
      <div class="flex gap-2">
        <div class="field flex-1">
          <input id="destination" bind:value={options.directory} placeholder="Select a folder" />
        </div>
        <button class="choice" onclick={browse}><FolderOpen size={17} /> Browse</button>
      </div>
      <label class="folder flex items-start gap-3">
        <input type="checkbox" bind:checked={options.subfolder} />
        <span>Create account folder
          <small>Automatically creates a subfolder named after the detected account or channel.</small>
        </span>
      </label>
      <button class="primary" disabled={!drafts.length || !options.directory.trim() || submitting || scanning} onclick={submit}>
        <ArrowDownToLine size={18} /> {drafts.length > 1 ? "Download batch" : "Download"}
      </button>
    </section>
    <aside>
      <div class="flex items-center justify-between">
        <h2>Queue</h2><span class="count">{jobs.length}</span>
      </div>
      {#if jobs.length}
        {#if activeJobs.length}
        <div class="summary">
          <div class="flex justify-between"><strong>Overall progress</strong>{completed} / {total ?? "?"} files {total ? Math.floor(100 * completed / total) + "%" : ""}</div>
          <progress aria-label="Overall progress" value={total ? completed / total : undefined}></progress>
        </div>
        {/if}
        {#each jobs.slice().reverse() as job (job.id)}
          <article>
            <strong class="block truncate" title={job.title}>{job.title}</strong>
            <div class="flex justify-between gap-2">
              <span class={{ ready: job.status === "Complete" }}>{job.status}</span>
              <span class="shrink-0">{job.completed} / {job.total ?? "?"} {job.total ? Math.floor(100 * job.completed / job.total) + "%" : ""}</span>
            </div>
            <progress aria-label="Source progress" value={job.total ? job.completed / job.total : undefined}></progress>
            <small class="truncate" title={job.file}>{job.file}</small>
            {#if job.status === "Downloading"}
              <progress aria-label="File transfer" value={job.transfer ?? undefined}></progress>
              {#if job.transfer !== null}{Math.floor(job.transfer * 100)}%{/if}
            {/if}
            {#if ["Downloading", "Queued"].includes(job.status)}
              <button class="link" onclick={() => control("cancel", job.id)}>Cancel</button>
            {:else if job.status !== "Complete" && job.retryable}
              <button class="link" onclick={() => control("retry", job.id)}>Retry</button>
            {/if}
          </article>
        {/each}
        {#if jobs.some(j => j.status === "Complete")}<button class="link" onclick={() => control("clear")}>Clear completed</button>{/if}
      {:else}
        <div class="empty"><Layers size={36}/><strong>Queue is empty</strong></div>
      {/if}
    </aside>
  {:else if page === "History"}
    <section>
      <div class="flex items-center justify-between">
        <h1 class="mb-0">History</h1>
        <button class="choice" onclick={() => newest = !newest}>{newest ? "Newest first" : "Oldest first"}</button>
      </div>
      {#if feedback}<p role="status">{feedback}</p>{/if}
      {#each newest ? history : history.slice().reverse() as entry (entry.id)}
        <article class="flex items-center gap-4">
          <img class="thumbnail" {@attach (node: HTMLImageElement) => thumbnail(node, entry.id)} alt="" />
          <div class="min-w-0 flex-1">
            <strong class="block truncate">{entry.title}</strong>
            <small class="truncate">{entry.account ?? ""} {entry.path.split(/[\\/]/).pop()}</small>
            <small>{(entry.size / 1048576).toFixed(2)} MB · {entry.duration ? Math.round(entry.duration) + " s · " : ""}{new Date(entry.saved * 1000).toLocaleString()}</small>
          </div>
          <button class="choice" onclick={() => fileAction(entry, "play")}>Play</button>
          <button class="choice" onclick={() => fileAction(entry, "reveal")}>Reveal</button>
          <button class="choice" onclick={() => fileAction(entry, "copy")}>Copy path</button>
        </article>
      {:else}<p class="mt-4">No completed downloads.</p>{/each}
    </section>
  {:else}
    <section>
      <h1>Media player</h1>
      <div class="flex gap-2 mb-5">
        <select class="field flex-1" aria-label="Media player" value={player} onchange={event => choosePlayer(event.currentTarget.value)}>
          <option value="">System default</option>
          {#each [...new Set([player, ...players].filter(Boolean))] as path}
            <option value={path}>{path}</option>
          {/each}
        </select>
        <button class="choice" onclick={browsePlayer}>Browse</button>
        <button class="choice" onclick={async () => { players = await invoke<string[]>("players"); feedback = players.length + " players found"; }}>Scan installed players</button>
      </div>
      {#if feedback}<p role="status">{feedback}</p>{/if}
      <div class="flex items-center justify-between mb-5">
        <h1 class="mb-0">Packages</h1>
        <button class="choice" onclick={checkTools}>Check again</button>
      </div>
      {#if installError}<p class="error mb-4">{installError}</p>{/if}
      {#each ["Core engines", "Core utility", "Optional integrations"] as group, index}
        <h2>{group}</h2>
        <div class="packages">
          {#each tools.filter(tool => (tool.name === "FFmpeg" ? 1 : ["yt-dlp", "gallery-dl"].includes(tool.name) ? 0 : 2) === index) as tool}
            <article>
              <div class="flex items-center justify-between gap-2">
                <strong>{tool.name}</strong>
                <span>{tool.planned ? "Planned" : tool.version ?? "Missing"}</span>
              </div>
              <p>{tool.description}</p>
              <small>{tool.license}</small>
              <div class="flex items-center justify-between mt-4">
                <button class="link" onclick={() => invoke("upstream", { name: tool.name })}>Repository ↗</button>
                {#if tool.installable}
                  <button class="choice" disabled={!!installing} onclick={() => install(tool.name)}>
                    {installing === tool.name ? "Installing…" : tool.version ? "Update" : "Install"}
                  </button>
                {/if}
              </div>
            </article>
          {/each}
        </div>
      {/each}
    </section>
  {/if}
  <section hidden={page !== "Settings"} class="preferences">
    <Preferences />
  </section>
</main>
