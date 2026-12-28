<script lang="ts">
  import type { Snippet } from "svelte";
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";

  type ResizeDirection =
    | "East"
    | "North"
    | "NorthEast"
    | "NorthWest"
    | "South"
    | "SouthEast"
    | "SouthWest"
    | "West";

  const resize_handles: {
    direction: ResizeDirection;
    class: string;
  }[] = [
    {
      direction: "North",
      class: "top-0 left-1 right-1 h-2 -translate-y-1/2 cursor-ns-resize",
    },
    {
      direction: "South",
      class: "bottom-0 left-1 right-1 h-2 translate-y-1/2 cursor-ns-resize",
    },
    {
      direction: "West",
      class: "left-0 top-1 bottom-1 w-2 -translate-x-1/2 cursor-ew-resize",
    },
    {
      direction: "East",
      class: "right-0 top-1 bottom-1 w-2 translate-x-1/2 cursor-ew-resize",
    },
    {
      direction: "NorthWest",
      class:
        "left-0 top-0 size-2 -translate-x-1/2 -translate-y-1/2 cursor-nwse-resize",
    },
    {
      direction: "NorthEast",
      class:
        "right-0 top-0 size-2 translate-x-1/2 -translate-y-1/2 cursor-nesw-resize",
    },
    {
      direction: "SouthWest",
      class:
        "left-0 bottom-0 size-2 -translate-x-1/2 translate-y-1/2 cursor-nesw-resize",
    },
    {
      direction: "SouthEast",
      class:
        "right-0 bottom-0 size-2 translate-x-1/2 translate-y-1/2 cursor-nwse-resize",
    },
  ];

  let props: { children: Snippet } = $props();
  let maximized = $state(false);

  onMount(() => {
    const window = getCurrentWindow();
    let cancelled = false;
    void window.isMaximized().then((value) => {
      if (!cancelled) maximized = value;
    });
    let unlisten: (() => void) | undefined;
    void window
      .onResized(() => {
        void window.isMaximized().then((value) => {
          if (!cancelled) maximized = value;
        });
      })
      .then((fn) => {
        if (cancelled) {
          fn();
        } else {
          unlisten = fn;
        }
      });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  });

  function start_resize(event: PointerEvent, direction: ResizeDirection) {
    if (event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    void getCurrentWindow().startResizeDragging(direction);
  }
</script>

<div class="w-dvw h-dvh {maximized ? 'bg-base-100' : 'p-6'}">
  {#if maximized}
    {@render props.children()}
  {:else}
    <div class="relative w-full h-full">
      <div
        class="w-full h-full overflow-clip rounded-box bg-base-100 border border-neutral-400 shadow-lg"
      >
        {@render props.children()}
      </div>
      {#each resize_handles as handle (handle.direction)}
        <button
          aria-hidden="true"
          tabindex="-1"
          class="absolute z-100 {handle.class}"
          onpointerdown={(event) => start_resize(event, handle.direction)}
        ></button>
      {/each}
    </div>
  {/if}
</div>
