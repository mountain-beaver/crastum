<script lang="ts">
  // Folders inside folders. Opening one asks it; a folder gets its number only after every folder
  // inside it has one, so the answers climb from the deepest ones.
  import './board.css'
  import type { RecursionModel } from './model.svelte'
  import type { Words } from './words'

  let { model, words }: { model: RecursionModel; words: Words } = $props()
</script>

<div class="rc-board">
  <ul class="tree">
    {#each model.rows as row (row.folder.id)}
      <li style:padding-left="calc({row.depth} * var(--indent))">
        <button type="button" class:open={row.open} class:answered={row.total !== null} aria-expanded={row.open} onclick={() => model.openFolder(row.folder.id)}>
          <span class="name">{words.folders[row.folder.id]}</span>
          {#if row.open}
            <span class="files" role="img" aria-label={words.files(row.folder.files)}>
              {#each { length: row.folder.files } as _, i (i)}<i></i>{/each}
            </span>
          {/if}
          <span class="answer">{row.total ?? (row.open ? words.waits : words.shut)}</span>
        </button>
      </li>
    {/each}
  </ul>
</div>

<style>
  .tree {
    --indent: 40px;

    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
    /* Room for the focus ring: a box that scrolls cuts off what sticks out of it. */
    margin: -4px;
    padding: 4px;
    overflow-y: auto;
    list-style: none;
  }

  li {
    display: flex;
    flex: 0 1 78px;
    min-height: 28px;
  }

  button {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
    padding: 0 var(--space-4);
    border: 1px dashed var(--line-strong);
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--text-strong);
    font: inherit;
    font-size: 17px;
    text-align: left;
    cursor: pointer;
  }

  button.open {
    border: 1px solid var(--link-1);
    background: var(--surface-raised);
    cursor: default;
  }

  button.answered {
    border-color: var(--line);
  }

  .name {
    font-weight: var(--weight-medium);
    white-space: nowrap;
  }

  .files {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  i {
    width: 12px;
    height: 17px;
    border-radius: 2px;
    background: var(--text-muted);
  }

  .answer {
    margin-left: auto;
    color: var(--text-muted);
    white-space: nowrap;
  }

  .open .answer {
    color: var(--link-1);
  }

  .answered .answer {
    color: var(--link-2);
    font-size: 30px;
    font-weight: var(--weight-semibold);
    font-variant-numeric: tabular-nums;
  }

  @media (max-width: 1099px) {
    .tree {
      --indent: 18px;

      gap: 2px;
    }

    li {
      flex-basis: 46px;
    }

    button {
      padding: 0 var(--space-3);
      font-size: var(--text-small);
    }

    .files {
      gap: 3px;
    }

    i {
      width: 7px;
      height: 10px;
    }

    .answered .answer {
      font-size: 17px;
    }
  }

  @media (hover: hover) {
    button:not(.open):hover {
      background: var(--hover);
    }
  }
</style>
