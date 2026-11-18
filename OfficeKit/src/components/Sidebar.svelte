<script lang="ts">
  import House from "lucide-svelte/icons/house";
  import FileText from "lucide-svelte/icons/file-text";
  import ImageIcon from "lucide-svelte/icons/image";
  import StickyNote from "lucide-svelte/icons/sticky-note";
  import MessageSquareText from "lucide-svelte/icons/message-square-text";
  import Users from "lucide-svelte/icons/users";
  import AlarmClock from "lucide-svelte/icons/alarm-clock";
  import FolderOpen from "lucide-svelte/icons/folder-open";
  import Settings from "lucide-svelte/icons/settings";
  import { nav, go, type Route } from "../lib/ui.svelte";
  import { db } from "../lib/data.svelte";
  import { isOn } from "../lib/modules";

  let { dropTarget = "" }: { dropTarget?: string } = $props();

  const all: { route: Route; label: string; icon: typeof House }[] = [
    { route: "home", label: "Home", icon: House },
    { route: "pdf", label: "PDF tools", icon: FileText },
    { route: "images", label: "Images", icon: ImageIcon },
    { route: "notes", label: "Notes", icon: StickyNote },
    { route: "templates", label: "Templates", icon: MessageSquareText },
    { route: "contacts", label: "Contacts", icon: Users },
    { route: "reminders", label: "Reminders & Timers", icon: AlarmClock },
    { route: "files", label: "Files", icon: FolderOpen },
    { route: "settings", label: "Settings", icon: Settings },
  ];
  const items = $derived(all.filter((it) => isOn(db.settings.disabledModules, it.route)));
</script>

<nav aria-label="Main">
  {#each items as it, i}
    <button
      class="nav" class:on={nav.route === it.route} class:drop={dropTarget === it.route}
      data-route={it.route} data-label="{it.label}  (Ctrl+{i + 1})" aria-label={it.label}
      onclick={() => go(it.route)}
    >
      <it.icon size={21} strokeWidth={1.9} />
    </button>
  {/each}
</nav>

<style>
  nav { width: 58px; background: var(--panel); border-right: 1px solid var(--border); display: flex; flex-direction: column; align-items: center; padding: 10px 0; gap: 4px; flex-shrink: 0; }
  .nav { position: relative; width: 42px; height: 42px; padding: 0; border: none; background: transparent; border-radius: 10px; color: var(--muted); }
  .nav:hover { background: var(--panel-2); color: var(--text); }
  .nav.on { background: var(--accent-soft); color: var(--accent); }
  .nav.drop { outline: 2px solid var(--accent); background: var(--accent-soft); color: var(--accent); }
  .nav:nth-last-child(1) { margin-top: auto; }
  .nav::after {
    content: attr(data-label); position: absolute; left: 50px; top: 50%; transform: translateY(-50%);
    background: var(--text); color: var(--bg); padding: 4px 9px; border-radius: 6px; font-size: 12.5px;
    white-space: pre; opacity: 0; pointer-events: none; transition: opacity 0.12s; z-index: 40;
  }
  .nav:hover::after { opacity: 1; transition-delay: 0.35s; }
</style>
