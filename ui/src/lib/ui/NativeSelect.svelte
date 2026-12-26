<script lang="ts">
  // A native <select> that WebKit accepts under our CSP. WebKit gives the inside of a select made
  // in the page a style attribute of its own, which `style-src 'self'` refuses (Svelte makes every
  // element of a template there). One made in an inert document and then moved in has no such
  // problem. The parent styles it with `:global(select)`.
  interface Props {
    value: string
    options: readonly { value: string; label: string }[]
    /** The element comes too: a change that could not be saved is put back on it. */
    onchange: (value: string, select: HTMLSelectElement) => void
    /** The name, when no <label> around it gives one. */
    label?: string
    disabled?: boolean
    class?: string
    testid?: string
  }

  let { value, options, onchange, label, disabled = false, class: classes = '', testid }: Props = $props()
  let select: HTMLSelectElement | undefined = $state.raw()

  function mount(host: HTMLElement) {
    const template = document.createElement('template')
    template.innerHTML = '<select></select>'
    const element = template.content.firstElementChild!.cloneNode(true) as HTMLSelectElement
    element.addEventListener('change', () => onchange(element.value, element))
    host.append(element)
    select = element
    return () => element.remove()
  }

  $effect(() => {
    if (!select) return
    select.replaceChildren(...options.map((o) => new Option(o.label, o.value)))
    select.value = value
    select.disabled = disabled
    select.className = classes
    if (testid) select.dataset.testid = testid
    if (label) select.setAttribute('aria-label', label)
  })
</script>

<span {@attach mount}></span>

<style>
  span {
    display: contents;
  }
</style>
