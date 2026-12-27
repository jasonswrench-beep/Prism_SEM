// A file or a link dropped on the window would make the web view open it in place of the program. Text and the
// variables dragged to the diagram are left alone.

export function refuseDrops(target: EventTarget): void {
  const refuse = (e: Event) => {
    const data = (e as DragEvent).dataTransfer;
    if (!data?.types.some((t) => t === 'Files' || t === 'text/uri-list')) return;
    e.preventDefault();
    data.dropEffect = 'none';
  };
  target.addEventListener('dragover', refuse);
  target.addEventListener('drop', refuse);
}
