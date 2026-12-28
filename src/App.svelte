<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { formats, audioFormats, resolutions } from "./formats";
  import Preferences from "./Preferences.svelte";
  import { invoke, Channel } from "@tauri-apps/api/core";
  import { getVersion } from "@tauri-apps/api/app";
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
    dated: boolean; heights: number[]; collection: boolean; playlist: boolean;
    previews: string[]; platform: string;
  };
  type Options = {
    directory: string; subfolder: boolean; source_folder: boolean; playlist_folder: boolean; types: string[];
    format: string; height: number | null; after: string; before: string;
  };
  type Plan = { count: number; total: number | null; previews: string[]; types: string[] };
  type Draft = {
    source: Source; override?: Options; plan?: Plan; scan?: number;
    filter?: string; excluded?: boolean; issue?: string; job?: number;
  };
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
    managed: boolean; location: string; update: string | null;
  };
  let page = $state("Download");
  type Entry = {
    id: number; path: string; title: string; account: string | null;
    size: number; duration: number | null; saved: number; site: string | null; category: string;
  };
  let history = $state<Entry[]>([]);
  let newest = $state(true);
  let version = $state("");
  let update = $state("");
  let query = $state("");
  let category = $state("");
  let expert = $state<number | null>(null);
  const colors: Record<string,string> = {
    YouTube:"#fa5353", X:"#aaaeb5", Instagram:"#df5498", Reddit:"#ff642e", Twitch:"#a275ff",
    TikTok:"#2bd9db", Patreon:"#fe7770", Spotify:"#28cc63", SoundCloud:"#ff8328", Vimeo:"#24baff",
  };
  const filtered = $derived(history.filter(entry => (!category || entry.category === category)
    && [entry.title, entry.account, entry.path, entry.site].join(" ").toLowerCase().includes(query.trim().toLowerCase())));

  async function deleteHistory(entry?: Entry, file = false) {
    const prompt = file ? "Permanently delete " + entry?.path + " from disk and history?"
      : entry ? "Remove this entry from history? The file stays on disk." : "Clear all history? Your files stay on disk.";
    if (!confirm(prompt)) return;
    try {
      await invoke("history_remove", { id: entry?.id, file: file ? entry?.path : null });
      history = await invoke<Entry[]>("history_list");
      expert = null;
    } catch (reason) { feedback = String(reason); }
  }
  let player = $state("");
  let players = $state<string[]>([]);
  let feedback = $state("");

  async function navigate(name: string) {
    page = name;
    feedback = "";
    try {
      if (page === "History") history = await invoke<Entry[]>("history_list");
      if (page === "Settings") {
        player = await invoke<string>("player", { value: null });
        if (!players.length) players = await invoke<string[]>("players");
      }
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
  let batch = $state<Options>({ directory: "", subfolder: true, source_folder: false, playlist_folder: false, types: [], format: "", height: null, after: "", before: "" });
  let drafts = $state<Draft[]>([]);
  let current = $state(-1);
  let tools = $state<Package[]>([]);
  const groups = $derived.by(() => {
    const result = new Map<string, Draft[]>();
    for (const draft of drafts) {
      const key = draft.source.playlist ? "Playlists" : draft.source.platform;
      if (!result.has(key)) result.set(key, []);
      result.get(key)!.push(draft);
    }
    return result;
  });
  const selectedDrafts = $derived(drafts.filter(d => !d.excluded));
  function count(draft: Draft) {
    const settings = draft.override ?? batch;
    if (draft.plan?.total != null) return draft.plan.total;
    if (draft.issue && draft.source.collection) return null;
    if (draft.source.dated && (settings.after || settings.before) || draft.source.engine === "gallery-dl" && settings.types.length && draft.source.collection) return null;
    return draft.source.total;
  }
  function summary(list: Draft[]) {
    const total = list.reduce((sum,d) => sum + (count(d) ?? d.plan?.count ?? 0), 0);
    const pending = list.some(d => count(d) === null);
    const kinds = new Set(list.map(d => {
      const types = (d.override ?? batch).types;
      return types.length === 1 ? types[0] : d.source.types[0];
    }));
    const name = kinds.size === 1 && kinds.has("Videos") ? "video" : kinds.size === 1 && kinds.has("Photos") ? "photo" : "file";
    return (pending && !total ? "Counting…" : total + (pending ? "+" : "") + " " + name + (total === 1 ? "" : "s"));
  }
  const source = $derived(drafts[current]?.source ?? (drafts.length === 1 ? drafts[0].source : undefined));
  const options = $derived(drafts[current]?.override ?? batch);
  const hasPlaylist = $derived(source ? source.playlist : drafts.some(d => d.source.playlist));
  $effect(() => {
    if (batch.playlist_folder && !drafts.some(d => d.source.playlist)) {
      batch.playlist_folder = false;
      batch.subfolder = true;
    }
  });
  const choices = $derived(source?.types ?? [...new Set(drafts.flatMap(d => d.source.types))]);
  const audio = $derived(options.types.length === 1 && options.types[0] === "Audio");
  const ffmpeg = $derived(tools.find(t => t.name === "FFmpeg"));
  let standard = $state("");
  let quality = $state(0);
  const compatible = $derived(!source || source.types.includes("Videos") ? formats : audioFormats);
  let installing = $state("");
  let installError = $state("");
  let jobs = $state<Job[]>([]);
  let error = $state("");
  let scanning = $state(false);
  let pending = $state(0);
  let checking = $state(false);
  let scanId = 0;
  let activeScans = 0;
  const waiting: Draft[] = [];
  let planningTimer: ReturnType<typeof setTimeout>;
  function stop(draft: Draft) {
    if (draft.scan) invoke("stop_plan", {id: draft.scan});
    const queued = waiting.indexOf(draft);
    if (queued >= 0) waiting.splice(queued,1);
    draft.scan = undefined;
    draft.filter = undefined;
    draft.plan = undefined;
  }

  function runPlans() {
    while (activeScans < 2 && waiting.length) {
      const draft = waiting.shift()!;
      if ((!drafts.includes(draft) && !draft.job) || draft.scan || draft.excluded || draft.plan?.total != null) continue;
      const id = ++scanId;
      draft.scan = id;
      activeScans++;
      const progress = new Channel<Plan>();
      progress.onmessage = update => {
        if (draft.scan === id) draft.plan = update;
      };
      const settings = draft.override ?? batch;
      const request = { ...settings, source:draft.source, types:settings.types.filter(t => draft.source.types.includes(t)),
        after: draft.source.dated ? settings.after : "", before: draft.source.dated ? settings.before : "" };
      invoke<Plan>("plan", {id, request, progress}).then(result => {
        if (draft.scan !== id) return;
        draft.plan = result;
        if (draft.source.engine === "gallery-dl") {
          draft.source.types = [...new Set([...draft.source.types,...result.types])];
        }
        if (draft.job) return invoke("plan_total", {id:draft.job,total:result.total});
      }).catch(reason => {
        if (draft.scan === id) draft.issue = String(reason);
      }).finally(() => {
        if (draft.scan === id) draft.scan = undefined;
        activeScans--;
        runPlans();
      });
    }
  }

  $effect(() => {
    for (const draft of drafts) {
      const settings = draft.override ?? batch;
      const filter = JSON.stringify([settings.after, settings.before, settings.types, draft.excluded]);
      if (filter === draft.filter) continue;
      untrack(() => {
        stop(draft);
        draft.filter = filter;
        draft.issue = "";
        if (!draft.excluded && ["gallery-dl","yt-dlp"].includes(draft.source.engine)
          && (draft.source.collection || draft.source.dated && (settings.after || settings.before))) {
          waiting.push(draft);
          clearTimeout(planningTimer);
          planningTimer = setTimeout(runPlans, 250);
        }
      });
    }
  });
  let submitting = $state(false);
  let revision = 0;
  let timer: ReturnType<typeof setTimeout>;
  const activeJobs = $derived(jobs.filter(job => ["Complete", "Downloading", "Queued"].includes(job.status)));
  const completed = $derived(activeJobs.reduce((sum, job) => sum + job.completed, 0));
  const total = $derived(activeJobs.every(job => job.total !== null)
    ? activeJobs.reduce((sum, job) => sum + (job.total ?? 0), 0) : null);

  onMount(() => {
    downloadDir().then(path => { if (!batch.directory) batch.directory = path; }).catch(() => {});
    getVersion().then(value => version = value);
    checkTools();
    let closed = false;
    let refresh: ReturnType<typeof setTimeout>;
    async function poll() {
      try {
        const next = await invoke<Job[]>("jobs");
        if (JSON.stringify(next) !== JSON.stringify(jobs)) jobs = next;
      } catch (reason) { error = String(reason); }
      if (!closed) refresh = setTimeout(poll, jobs.some(j => ["Downloading","Queued"].includes(j.status)) ? 400 : 2500);
    }
    poll();
    return () => { closed = true; clearTimeout(refresh); clearTimeout(timer); clearTimeout(planningTimer); };
  });

  async function checkTools(updates = false) {
    checking = true;
    try { tools = await invoke<Package[]>("tools", {updates}); }
    catch (reason) { installError = String(reason); }
    finally { checking = false; }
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
    clearTimeout(timer);
    url = value;
    error = "";
    scanning = !!url.trim();
    if (scanning) timer = setTimeout(add, 450);
  }

  async function add() {
    clearTimeout(timer);
    const links = [...new Set(url.trim().split(/\s+/).filter(Boolean))];
    if (!links.length) return;
    scanning = false;
    url = "";
    pending += links.length;
    const generation = revision;
    async function probe() {
      while (links.length && generation === revision) {
        const link = links.shift()!;
        try {
          const result = await invoke<Source>("analyze", {url:link});
          if (revision !== generation || drafts.some(d => d.source.url === result.url)) continue;
          if (drafts.length === 1 && (batch.format || batch.height || batch.before || batch.after)) {
            drafts[0].override ??= { ...batch };
            batch.format = batch.before = batch.after = "";
            batch.height = null;
          }
          drafts.push({source:result});
          if (drafts.length > 1) current = -1;

        } catch (reason) {
          if (generation === revision) error = String(reason);
        } finally { if (generation === revision) pending--; }
      }
    }
    await Promise.all([probe(),probe()]);
  }

  function removeDraft(draft:Draft) {
    stop(draft);
    drafts = drafts.filter(d => d !== draft);
    current = -1;

  }

  function clearDownloads() {
    revision++;
    pending = 0;
    for (const draft of drafts) stop(draft);
    drafts = [];
    current = -1;

    detect("");
  }

  function selected(type: string) {
    return type === "All" ? !options.types.length : options.types.includes(type);
  }

  function select(type: string) {
    if (type === "All") options.types = [];
    else if (options.types.includes(type)) options.types = options.types.filter(item => item !== type);
    else options.types = [...options.types, type];
    options.format = "";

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
      const selected = selectedDrafts;
      if (selected.some(d => d.source.collection) && await invoke<string>("preference",{key:"warning"}) !== "off") {
        const note = selected.some(d => count(d) === null) ? " Discovery is still running." : "";
        if (!confirm("Download " + summary(selected) + " from the selected sources?" + note)) return;
      }
      for (const draft of selected) {
        const settings = draft.override ?? batch;
        const types = settings.types.filter(t => draft.source.types.includes(t));
        if (settings.types.length && !types.length || count(draft) === 0) continue;
        const chosen = settings.format || standard;
        const format = draft.source.engine === "yt-dlp" && chosen !== "Original"
          && (audioFormats.includes(chosen) || types[0] !== "Audio" && draft.source.types.includes("Videos")) ? chosen : "";
        const height = draft.source.engine === "yt-dlp" && !audioFormats.includes(format) && types[0] !== "Audio" && draft.source.types.includes("Videos")
          ? settings.height ?? quality : 0;
        const request = { ...settings, playlist_folder: settings.playlist_folder && draft.source.playlist, format, height: height || null, source:{...draft.source,total:count(draft)}, types, planned:draft.plan?.total != null,
          after: draft.source.dated ? settings.after : "", before: draft.source.dated ? settings.before : "" };
        if (!draft.scan && waiting.includes(draft)) draft.override = {...settings};
        draft.job = await invoke<number>("enqueue", {request});
        if (draft.plan?.total != null && !request.planned) await invoke("plan_total", {id:draft.job,total:draft.plan.total});
        drafts = drafts.filter(d => d !== draft);
        current = -1;
      }
      batch.types = [];
      batch.format = batch.before = batch.after = "";
      batch.height = null;

      detect("");
      jobs = await invoke<Job[]>("jobs");
    } catch (reason) { error = String(reason); }
    finally { submitting = false; }
  }

  async function control(action: string, id = 0) {
    if (action === "clear_queue" && !confirm("Cancel all active transfers and remove all queue entries? Saved files stay on disk.")) return;
    try {
      await invoke("control", {action,id});
      jobs = await invoke<Job[]>("jobs");
    }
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
  {#if update && page !== "Settings"}
    <button class="link ml-auto" onclick={() => navigate("Settings")}>Update {update} available</button>
  {/if}
</header>

<main>
  {#if page === "Download"}
    <section class="workspace">
      <div class="sources">
      <div class="flex items-center justify-between mb-4">
        <h1 class="mb-0">Download</h1>
        {#if drafts.length || pending}<button class="link" disabled={submitting} onclick={clearDownloads}>Clear Downloads</button>{/if}
      </div>
      {#each [...groups] as [name, group] (name)}
        <details open>
          <summary>{name === "Playlists" ? group.length + (group.length === 1 ? " playlist" : " playlists") + " · " + summary(group) : summary(group) + " – " + name}</summary>
          {#each group as draft (draft.source.url)}
            {const index = $derived(drafts.indexOf(draft))}
            {#if draft.source.playlist}
              <label class="flex gap-2 items-center" title="Include this playlist in the download. Spotify saves a metadata manifest.">
                <input type="checkbox" checked={!draft.excluded} onchange={event => draft.excluded = !event.currentTarget.checked} />
                Download playlist · {draft.source.platform}
              </label>
            {/if}
        <div class="flex items-center gap-2">
          <button class={["preview", "min-w-0 flex-1 text-left", { active: current === index }]}
            onclick={() => { current = index; draft.override ??= { ...batch, playlist_folder: batch.playlist_folder && draft.source.playlist, types: batch.types.filter(t => draft.source.types.includes(t)) }; }}>
            {#each draft.plan?.previews ?? draft.source.previews as image}
              <img class="source-image" loading="lazy" referrerpolicy="no-referrer" src={image} alt="" />
            {/each}
            <div class="min-w-0 flex-1">
              <strong class="block truncate">{draft.source.title}</strong>
              <div class="details flex items-center gap-2">
                {#if draft.source.account}<UserRound size={14} /><span class="truncate">{draft.source.account}</span> · {/if}
                {draft.source.platform} · {draft.source.engine === "twitch-downloader-cli" ? "TwitchDownloaderCLI" : draft.source.engine}
              </div>
            </div>
            <span class="ready"><CircleCheck size={16}/> {draft.override ? "Custom" : ["patreon-dl", "instaloader", "spotdl"].includes(draft.source.engine) ? "Detected" : "Ready"}</span>
          </button>
          <button aria-label="Remove source" disabled={submitting} onclick={() => removeDraft(draft)}><X size={16}/></button>
        </div>
        {#if draft.issue}<small class="error">{draft.issue}</small>{:else if draft.source.collection}
          <small>{summary([draft])}{draft.scan ? " · Scanning…" : ""}</small>
        {/if}
          {/each}
        </details>
      {/each}
      <label class="mt-4" for="url">Source URL</label>
      <div class={["field", { subdued: drafts.length && !url }]}>
        <Link2 size={19} />
        <input id="url" value={url} oninput={event => detect(event.currentTarget.value)} onkeydown={event => { if (event.key === "Enter") add(); }}
          disabled={submitting} placeholder="Paste a link to a video, gallery or channel" />
        {#if url}
          <button aria-label="Clear URL" onclick={() => detect("")}><X size={17}/></button>
        {/if}
      </div>
      <div class="preview" aria-live="polite">
        {#if scanning || pending}
          <LoaderCircle class="animate-spin" size={18} /> Analyzing source…
        {:else if error}
          <span class="error">{error}</span>
        {:else if current >= 0}
          <button class="link" onclick={() => { drafts[current].override = undefined; current = -1; }}>Use batch settings</button>
          <button class="link" onclick={() => { current = -1; }}>Edit batch</button>
        {:else if drafts.length}
          <strong>Batch settings</strong>
        {:else}
          <span>Source details will appear here.</span>
        {/if}
      </div>
      </div>
      <div class="options">
      <h2>Media type</h2>
      <div class="flex flex-wrap gap-2">
        {#each ["All", ...choices] as type}
          <button class={["choice", { active: selected(type) }]} aria-pressed={selected(type)} disabled={!drafts.length} onclick={() => select(type)}>
            {#if selected(type)}<Check size={15}/>{/if}{type}
          </button>
        {/each}
      </div>
      {#if source?.engine === "yt-dlp" || !source && drafts.some(d => d.source.engine === "yt-dlp")}
        {#if ffmpeg?.version}
          <label for="format" class="mt-4">Format</label>
          <select class="field w-full" id="format" bind:value={options.format}>
            <option value="">Default ({standard || "Original"})</option>
            <option value="Original">Original</option>
            {#each compatible as format}<option value={format}>{format}</option>{/each}
          </select>
        {:else if ffmpeg?.installable}
          <button class="link" onclick={() => install("FFmpeg")} disabled={!!installing}>
            {installing ? "Installing…" : "Install FFmpeg for conversion"}
          </button>
        {/if}
        {#if !audio && !audioFormats.includes(options.format || standard) && (!source || source.types.includes("Videos"))}
          <label for="quality">Quality</label>
          <select class="field w-full" id="quality" bind:value={options.height}>
            <option value={null}>Default ({quality ? quality + "p" : "Best available"})</option>
            <option value={0}>Best available</option>
            {#each source?.heights.length ? source.heights : resolutions as height}<option value={height}>{height}p</option>{/each}
          </select>
        {/if}
      {/if}
      {#if source?.dated || !source && drafts.some(d => d.source.dated)}
          <div class="flex gap-3 mt-4">
            <label>Date after<input class="field" type="date" bind:value={options.after}/></label>
            <label>Date before<input class="field" type="date" bind:value={options.before}/></label>
          </div>
      {/if}
      <label for="destination">Destination</label>
      <div class="flex gap-2">
        <div class="field flex-1">
          <input id="destination" bind:value={options.directory} placeholder="Select a folder" />
        </div>
        <button class="choice" onclick={browse}><FolderOpen size={17} /> Browse</button>
      </div>
      <div class="flex gap-5 flex-wrap mt-4">
        <label class="folder flex items-start gap-2" title="Create a platform folder such as YouTube inside your destination.">
          <input type="checkbox" bind:checked={options.source_folder} /> Create source folder
        </label>
        <label class="folder flex items-start gap-2" title="Create a subfolder named after the detected account or channel, inside the source folder when enabled.">
          <input type="checkbox" bind:checked={options.subfolder}
            onchange={() => { if (options.subfolder) options.playlist_folder = false; }} /> Create account folder
        </label>
        {#if hasPlaylist}
          <label class="folder flex items-start gap-2" title="Group downloads by playlist name. When enabled with a source folder, the playlist goes inside it.">
            <input type="checkbox" bind:checked={options.playlist_folder}
              onchange={() => { if (options.playlist_folder) options.subfolder = false; }} /> Create playlist folder
          </label>
        {/if}
      </div>
      {#if selectedDrafts.length}
        <small aria-live="polite">{selectedDrafts.some(d => count(d) === null) ? summary(selectedDrafts) + " · Discovery in progress" : summary(selectedDrafts) + " will be downloaded"}</small>
      {/if}
      <button class="primary" disabled={!selectedDrafts.some(d => count(d) !== 0) || !options.directory.trim() || submitting || scanning || pending > 0} onclick={submit}>
        <ArrowDownToLine size={18} /> {drafts.length > 1 ? "Download batch" : "Download"}
      </button>
      </div>
    </section>
    <aside>
      <div class="flex items-center justify-between">
        <h2>Queue · {jobs.length}</h2>
        {#if jobs.length}<button class="link" onclick={() => control("clear_queue")}>Clear Queue</button>{/if}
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
            <button class="link" onclick={() => control("remove",job.id)}>Remove</button>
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
        <input type="search" class="field flex-1 mx-5" placeholder="Search history" aria-label="Search history" bind:value={query} />
        <select class="field mr-3" aria-label="Category" bind:value={category}>
          <option value="">All categories</option>
          {#each [...new Set(history.map(entry => entry.category))] as kind}
            <option value={kind}>{kind}</option>
          {/each}
        </select>
        <button class="link mr-4" disabled={!history.length} onclick={() => deleteHistory()}>Clear history</button>
        <button class="choice" onclick={() => newest = !newest}>{newest ? "Newest first" : "Oldest first"}</button>
      </div>
      {#if feedback}<p role="status">{feedback}</p>{/if}
      {#each newest ? filtered : filtered.slice().reverse() as entry (entry.id)}
        <article class="history flex items-center gap-4" style:border-left-color={colors[entry.site ?? ""] ?? "var(--border)"}>
          <img class="thumbnail" {@attach (node: HTMLImageElement) => thumbnail(node, entry.id)} alt="" />
          <div class="min-w-0 flex-1">
            <strong class="block truncate">{entry.title}</strong>
            <small class="truncate">{entry.site ?? ""} · {entry.category} · {entry.account ?? ""} {entry.path.split(/[\\/]/).pop()}</small>
            <small>{(entry.size / 1048576).toFixed(2)} MB · {entry.duration ? Math.round(entry.duration) + " s · " : ""}{new Date(entry.saved * 1000).toLocaleString()}</small>
          </div>
          <button class="choice" onclick={() => fileAction(entry, "play")}>Play</button>
          <button class="choice" onclick={() => fileAction(entry, "reveal")}>Reveal</button>
          <button class="choice" title="Remove from history" onclick={() => deleteHistory(entry)}>Delete</button>
          <div class="relative">
            <button class="choice" aria-label="More actions" aria-expanded={expert === entry.id} onclick={() => expert = expert === entry.id ? null : entry.id}>…</button>
            {#if expert === entry.id}
              <div class="actions">
                <button onclick={() => { expert = null; fileAction(entry, "copy"); }}>Copy path</button>
                <button class="error" onclick={() => deleteHistory(entry,true)}>Delete file from disk</button>
              </div>
            {/if}
          </div>
        </article>
      {:else}<p class="mt-4">{history.length ? "No matching downloads." : "No completed downloads."}</p>{/each}
    </section>
  {:else}
    <section>
      <h1>Media player</h1>
      <div class="flex gap-2 mb-5">
        <select class="field flex-1" aria-label="Media player" title="Choose the app that opens downloads from History." value={player} onchange={event => choosePlayer(event.currentTarget.value)}>
          <option value="">System default</option>
          {#each [...new Set([player, ...players].filter(Boolean))] as path}
            <option value={path}>{path.startsWith("shell:AppsFolder") ? "Screenbox (Microsoft Store)" : path}</option>
          {/each}
        </select>
        <button class="choice" title="Choose a player executable." onclick={browsePlayer}>Browse</button>
        <button class="choice" onclick={async () => { players = await invoke<string[]>("players"); feedback = players.length + " players found"; }}>Scan installed players</button>
      </div>
      {#if feedback}<p role="status">{feedback}</p>{/if}
      <div class="flex items-center justify-between mb-5">
        <h1 class="mb-0">Packages</h1>
        <button class="choice" disabled={checking} title="Scan installed tools and look for newer yt-dlp and gallery-dl releases." onclick={() => checkTools(true)}>{checking ? "Checking…" : "Check for updates"}</button>
      </div>
      {#if installError}<p class="error mb-4">{installError}</p>{/if}
      {#each ["Core engines", "Core utility", "Optional integrations"] as group, index}
        <h2>{group}</h2>
        <div class="packages">
          {#each tools.filter(tool => (tool.name === "FFmpeg" ? 1 : ["yt-dlp", "gallery-dl"].includes(tool.name) ? 0 : 2) === index) as tool}
            <article>
              <div class="flex items-center justify-between gap-2">
                <strong>{tool.name}</strong>
                <span title={tool.location}>{tool.planned ? "Planned" : tool.version ?? "Missing"}</span>
              </div>
              <p>{tool.description}</p>
              <small>{tool.license}{tool.version ? tool.managed ? " · Myriad-DL" : " · System" : ""}</small>
              {#if tool.update}<small>Version {tool.update} available{tool.managed ? "" : " · Update via your package manager"}</small>{/if}
              <div class="flex items-center justify-between mt-4">
                <button class="link" onclick={() => invoke("upstream", { name: tool.name })}>Repository ↗</button>
                {#if tool.installable && (!tool.version || tool.managed && (tool.update || !["yt-dlp","gallery-dl"].includes(tool.name)))}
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
    <Preferences bind:standard bind:quality bind:update />
    <small>Myriad-DL v{version} · Maximilian Jäger (MaximilianLJ)</small>
  </section>
</main>
<footer>v{version}</footer>
