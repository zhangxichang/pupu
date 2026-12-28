<script lang="ts">
  import { onMount } from "svelte";
  import icon from "../../icon.svg";
  import WindowControlBar from "./WindowControlBar.svelte";

  const is_web = import.meta.env.TAURI_ENV_PLATFORM === undefined;

  let title = $state("");

  onMount(() => {
    title = document.title;
  });
</script>

<div class="w-full h-full flex flex-col">
  <div class="flex justify-between" data-tauri-drag-region="deep">
    <div class="flex items-center gap-2 pl-1">
      <img src={icon} alt="" class="size-8" draggable="false" />
      <span class="select-none text-sm font-semibold">{title}</span>
    </div>
    {#if !is_web}
      <WindowControlBar />
    {/if}
  </div>
  <div class="flex-1"></div>
</div>
