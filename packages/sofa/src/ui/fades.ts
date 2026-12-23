/** For the `ref` of what scrolls: `ukp-up` and `ukp-down` say that there is more of it that way. */
export function fades(list: HTMLElement): void {
  const look = () => {
    list.classList.toggle('ukp-up', list.scrollTop > 2);
    list.classList.toggle('ukp-down', list.scrollTop + list.clientHeight < list.scrollHeight - 2);
  };
  // Neither outlives the element: nothing else holds it
  list.addEventListener('scroll', look, { passive: true });
  const sizes = new ResizeObserver(look);
  sizes.observe(list);
  new MutationObserver(look).observe(list, { childList: true, subtree: true });
}
