// The Gallery owns this local document. Plico supplies the position and clip.
export function mountEmbeddedDocument() {
  const element = document.createElement("iframe");
  element.title = "Embedded document example";
  element.sandbox = "";
  element.srcdoc = `<!doctype html>
<html lang="en">
<meta charset="utf-8">
<style>
body { font: 14px system-ui; color: #242131; margin: 16px; }
p { margin: 0 0 10px; }
</style>
<p>This content is rendered by the browser.</p>
<label><input type="checkbox"> Mark document as reviewed</label>
</html>`;
  element.style.position = "absolute";
  element.style.border = "0";
  element.style.background = "white";
  element.hidden = true;
  document.body.append(element);

  return (app, canvas) => {
    const view = JSON.parse(app.embedded_views(devicePixelRatio))
      .find(({ key }) => key.lo === 1 && key.hi === 1);
    element.hidden = !view;
    if (!view) return;
    const [left, top, right, bottom] = view.frame;
    const [clipLeft, clipTop, clipRight, clipBottom] = view.clip;
    const px = (value) => `${value}px`;
    const clip = [clipTop - top, right - clipRight, bottom - clipBottom, clipLeft - left];
    Object.assign(element.style, {
      left: px(canvas.left + left),
      top: px(canvas.top + top),
      width: px(right - left),
      height: px(bottom - top),
      borderRadius: view.radii.map(px).join(" "),
      clipPath: `inset(${clip.map(px).join(" ")})`,
      opacity: view.opacity,
      pointerEvents: view.interactive ? "auto" : "none",
    });
    element.inert = !view.interactive;
  };
}
