<script lang="ts">
  import { Maximize, Minimize, Minimize2, X } from "@lucide/svelte";
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";

  let maximized = $state(false);

  onMount(() => {
    const app_window = getCurrentWindow();
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    sync_maximized();
    void app_window
      .onResized(sync_maximized)
      .then((fn) => {
        if (cancelled) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(report_error);
    return () => {
      cancelled = true;
      unlisten?.();
    };
    function sync_maximized() {
      void app_window
        .isMaximized()
        .then((value) => {
          if (!cancelled) maximized = value;
        })
        .catch(report_error);
    }
  });

  function report_error(error: unknown) {
    console.error(error);
  }
  function minimize_window() {
    void getCurrentWindow().minimize().catch(report_error);
  }
  function toggle_maximize() {
    void getCurrentWindow().toggleMaximize().catch(report_error);
  }
  function close_window() {
    void getCurrentWindow().close().catch(report_error);
  }
</script>

<div class="flex">
  <button
    class="btn btn-square btn-ghost btn-sm rounded-none"
    onclick={minimize_window}
  >
    <Minimize2 class="size-4" />
  </button>
  <button
    class="btn btn-square btn-ghost btn-sm rounded-none"
    onclick={toggle_maximize}
  >
    {#if maximized}
      <Minimize class="size-4" />
    {:else}
      <Maximize class="size-4" />
    {/if}
  </button>
  <button
    class="btn btn-square btn-ghost btn-sm rounded-none btn-error text-error-content"
    onclick={close_window}
  >
    <X class="size-4" />
  </button>
</div>
