<script lang="ts">
  import { onMount } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { downloadDir } from "@tauri-apps/api/path";
  import { open } from "@tauri-apps/plugin-dialog";
  import {
    ArrowDownToLine, Check, CircleCheck, FolderOpen, History, Layers,
    Link2, LoaderCircle, Settings, UserRound, X
  } from "@lucide/svelte";
  const logo = new URL("../app-icon.png", import.meta.url).href;

  type Source = {
    url: string; engine: string; title: string; site: string;
    account: string | null; total: number | null; types: string[];
  };
  type Job = {
    id: number; status: string; title: string; total: number | null;
    completed: number; file: string; transfer: number | null;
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
  let url = $state("");
  let directory = $state("");
  let subfolder = $state(true);
  let source = $state<Source>();
  let types = $state<string[]>([]);
  let tools = $state<Package[]>([]);
  let installing = $state("");
  let installError = $state("");
  let jobs = $state<Job[]>([]);
  let error = $state("");
  let scanning = $state(false);
  let submitting = $state(false);
  let revision = 0;
  let timer: ReturnType<typeof setTimeout>;
  const completed = $derived(jobs.reduce((sum, job) => sum + job.completed, 0));
  const total = $derived(jobs.every(job => job.total !== null)
    ? jobs.reduce((sum, job) => sum + (job.total ?? 0), 0) : null);

  onMount(() => {
    downloadDir().then(path => directory = path).catch(() => directory = "");
    checkTools();
    const refresh = setInterval(async () => {
      jobs = await invoke<Job[]>("jobs");
    }, 400);
    return () => { clearInterval(refresh); clearTimeout(timer); };
  });

  async function checkTools() {
    tools = await invoke<Package[]>("tools");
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
    const current = ++revision;
    clearTimeout(timer);
    url = value;
    source = undefined;
    types = [];
    error = "";
    scanning = !!url.trim();
    if (!scanning) return;
    timer = setTimeout(async () => {
      try {
        const result = await invoke<Source>("analyze", { url: value.trim() });
        if (revision === current) source = result;
      } catch (reason) {
        if (revision === current) error = String(reason);
      } finally {
        if (revision === current) scanning = false;
      }
    }, 450);
  }

  function selected(type: string) {
    return type === "All" ? !types.length : types.includes(type);
  }

  function select(type: string) {
    if (type === "All") types = [];
    else if (types.includes(type)) types = types.filter(item => item !== type);
    else types = [...types, type];
  }

  async function browse() {
    try {
      const result = await open({ directory: true, multiple: false });
      if (typeof result === "string") directory = result;
    } catch (reason) { error = String(reason); }
  }

  async function submit() {
    submitting = true;
    try {
      await invoke("enqueue", { request: { source, directory, subfolder, types } });
      detect("");
      jobs = await invoke<Job[]>("jobs");
    } catch (reason) { error = String(reason); }
    finally { submitting = false; }
  }
</script>

<header class="flex items-center">
  <div class="brand flex items-center gap-3"><img src={logo} alt="" width="32" /> Myriad-DL</div>
  <nav class="flex gap-1">
    {#each pages as item}
      <button class={{ active: page === item.name }} onclick={() => page = item.name}>
        <item.icon size={17} />{item.name}
      </button>
    {/each}
  </nav>
</header>

<main>
  {#if page === "Download"}
    <section class="workspace">
      <h1>Download</h1>
      <label for="url">Source URL</label>
      <div class="field">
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
        {:else if source}
          <div class="min-w-0 flex-1">
            <strong class="block truncate" title={source.title}>{source.title}</strong>
            <div class="details flex items-center gap-2">
              {#if source.account}<UserRound size={14} /><span class="truncate">{source.account}</span> · {/if}
              {source.site} · {source.engine}
            </div>
          </div>
          <span class="ready"><CircleCheck size={16}/> Ready</span>
        {:else}
          <span>Source details will appear here.</span>
        {/if}
      </div>
      <h2>Media type</h2>
      <div class="flex flex-wrap gap-2">
        {#each ["All", ...(source?.types ?? [])] as type}
          <button class={["choice", { active: selected(type) }]} aria-pressed={selected(type)} disabled={!source} onclick={() => select(type)}>
            {#if selected(type)}<Check size={15}/>{/if}{type}
          </button>
        {/each}
      </div>
      <label for="destination">Destination</label>
      <div class="flex gap-2">
        <div class="field flex-1">
          <input id="destination" bind:value={directory} placeholder="Select a folder" />
        </div>
        <button class="choice" onclick={browse}><FolderOpen size={17} /> Browse</button>
      </div>
      <label class="folder flex items-start gap-3">
        <input type="checkbox" bind:checked={subfolder} />
        <span>Create account folder
          <small>Automatically creates a subfolder named after the detected account or channel.</small>
        </span>
      </label>
      <button class="primary" disabled={!source || !directory.trim() || submitting} onclick={submit}>
        <ArrowDownToLine size={18} /> Download
      </button>
    </section>
    <aside>
      <div class="flex items-center justify-between">
        <h2>Queue</h2><span class="count">{jobs.length}</span>
      </div>
      {#if jobs.length}
        <div class="summary">
          <div class="flex justify-between"><strong>Overall progress</strong>{completed} / {total ?? "?"} files</div>
          <progress aria-label="Overall progress" value={total ? completed / total : undefined}></progress>
        </div>
        {#each jobs.slice().reverse() as job (job.id)}
          <article>
            <strong class="block truncate" title={job.title}>{job.title}</strong>
            <div class="flex justify-between gap-2">
              <span class={{ ready: job.status === "Complete" }}>{job.status}</span>
              <span class="shrink-0">{job.completed} / {job.total ?? "?"}</span>
            </div>
            <progress aria-label="Source progress" value={job.total ? job.completed / job.total : undefined}></progress>
            <small class="truncate" title={job.file}>{job.file}</small>
            {#if job.status === "Downloading"}
              <progress aria-label="File transfer" value={job.transfer ?? undefined}></progress>
              {#if job.transfer !== null}{Math.floor(job.transfer * 100)}%{/if}
            {/if}
          </article>
        {/each}
      {:else}
        <div class="empty"><Layers size={36}/><strong>Queue is empty</strong></div>
      {/if}
    </aside>
  {:else if page === "History"}
    <section><h1>History</h1>
      {#each jobs.filter(job => job.status === "Complete") as job}
        <article>{job.title}<small>{job.file}</small></article>
      {:else}No completed downloads this session.{/each}
    </section>
  {:else}
    <section>
      <div class="flex items-center justify-between mb-5">
        <h1 class="mb-0">Packages</h1>
        <button class="choice" onclick={checkTools}>Check again</button>
      </div>
      {#if installError}<p class="error mb-4">{installError}</p>{/if}
      {#each ["Core engines", "Core utility", "Optional integrations"] as group, index}
        <h2>{group}</h2>
        <div class="packages">
          {#each tools.filter(tool => (tool.planned ? 2 : tool.name === "FFmpeg" ? 1 : 0) === index) as tool}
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
</main>
