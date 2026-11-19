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
  nav { width: 60px; background: var(--panel); border-right: 1px solid var(--border); display: flex; flex-direction: column; align-items: center; padding: var(--s-3) 0; gap: var(--s-1); }
  .nav {
    position: relative; width: 44px; height: 44px; padding: 0; border: none; background: transparent; border-radius: var(--radius); color: var(--muted); box-shadow: none;
    transition: background-color var(--dur-micro) var(--ease), color var(--dur-micro) var(--ease), transform var(--dur-micro) var(--ease);
  }
  .nav:hover:not(:disabled) { background: var(--panel-2); color: var(--text); border-color: transparent; }
  .nav:active:not(:disabled) { transform: scale(0.92); }
  .nav:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
  .nav.on { background: var(--accent-soft); color: var(--accent-ink); }
  .nav::before {
    content: ""; position: absolute; left: -8px; top: 12px; bottom: 12px; width: 3px; border-radius: 0 3px 3px 0; background: var(--accent);
    transform: scaleY(0); transition: transform var(--dur-short) var(--ease);
  }
  .nav.on::before { transform: scaleY(1); }
  .nav.drop { outline: 2px solid var(--accent); background: var(--accent-soft); color: var(--accent-ink); }
  .nav:nth-last-child(1) { margin-top: auto; }
  .nav::after {
    content: attr(data-label); position: absolute; left: 54px; top: 50%; transform: translateY(-50%);
    background: var(--text); color: var(--bg); padding: var(--s-1) var(--s-2); border-radius: var(--s-2); font-size: var(--t-sm);
    white-space: pre; opacity: 0; pointer-events: none; transition: opacity var(--dur-micro) var(--ease); z-index: 40;
  }
  .nav:hover::after { opacity: 1; transition-delay: 0.35s; }
  @media (prefers-reduced-motion: reduce) { .nav, .nav::before, .nav::after { transition: none; } }
</style>
