// Browser media clock and decode surface, following MyGO ui/video/element_js.go
// and ui/engine_video.go at 2b2ff53d. See licenses/MyGo-MIT.txt.
export class VideoElement {
  static fromBytes(bytes, type, wake) {
    if (bytes.length === 0) throw new Error("video: no data");
    if (!type) {
      const signature = (start, length) => String.fromCharCode(...bytes.subarray(start, start + length));
      if (signature(0, 4) === "\x1a\x45\xdf\xa3") type = "video/webm";
      else if (signature(4, 8) === "ftypqt  ") type = "video/quicktime";
      else type = "video/mp4";
    }
    const player = new VideoElement(wake);
    player.blobUrl = URL.createObjectURL(new Blob([bytes], { type }));
    player.el.src = player.blobUrl;
    return player;
  }

  static fromUrl(url, wake) {
    const player = new VideoElement(wake);
    player.el.src = url;
    return player;
  }

  constructor(wake) {
    this.el = document.createElement("video");
    this.canvas = document.createElement("canvas");
    this.ctx = this.canvas.getContext("2d", { willReadFrequently: true });
    if (!this.ctx) throw new Error("video frame canvas unavailable");
    this.wake = wake;
    this.fresh = false;
    this.closed = false;
    this.started = false;
    this.visible = true;
    this.reduced = false;
    this.request = null;
    this.playAttempt = 0;
    this.wantPlay = false;
    this.waiting = false;
    this.lastTime = -1;
    this.controller = new AbortController();
    const listen = (target, name, fn) => target.addEventListener(name, fn, { signal: this.controller.signal });
    this.el.playsInline = true;
    this.el.preload = "auto";
    this.el.crossOrigin = "anonymous";
    for (const name of ["loadeddata", "seeked", "loadedmetadata", "durationchange", "playing", "pause", "waiting", "ended", "error", "canplay"]) {
      listen(this.el, name, () => {
        if (this.closed) return;
        if (name === "loadeddata" || name === "seeked") this.fresh = true;
        if (name === "waiting") this.waiting = true;
        if (name === "playing" || name === "canplay" || name === "seeked") this.waiting = false;
        if (name === "ended" && this.el.ended) {
          this.wantPlay = false;
          this.started = false;
        }
        this.schedule();
        this.wake();
      });
    }
    listen(document, "visibilitychange", () => this.sync());
    this.motion = window.matchMedia("(prefers-reduced-motion: reduce)");
    listen(this.motion, "change", () => this.sync());
  }

  held() {
    return this.el.muted && (!this.visible || document.hidden || this.reduced || this.motion.matches);
  }

  schedule() {
    if (this.closed || this.request !== null || !this.visible || document.hidden || this.el.paused || this.el.ended) return;
    const frame = () => {
      this.request = null;
      if (this.closed) return;
      if (this.el.readyState >= 2 && (this.rvfc || this.lastTime !== this.el.currentTime)) {
        this.lastTime = this.el.currentTime;
        this.fresh = true;
        this.wake();
      }
      this.schedule();
    };
    this.rvfc = typeof this.el.requestVideoFrameCallback === "function";
    this.request = this.rvfc ? this.el.requestVideoFrameCallback(frame) : requestAnimationFrame(frame);
  }

  cancelFrame() {
    if (this.request === null) return;
    if (this.rvfc) this.el.cancelVideoFrameCallback(this.request);
    else cancelAnimationFrame(this.request);
    this.request = null;
  }

  sync() {
    if (this.closed) return;
    const shouldPlay = this.wantPlay && !this.held();
    if (!this.visible || document.hidden || !shouldPlay) this.cancelFrame();
    if (shouldPlay === this.started) {
      this.schedule();
      return;
    }
    this.started = shouldPlay;
    const attempt = ++this.playAttempt;
    if (!shouldPlay) {
      this.el.pause();
      return;
    }
    // WebKit may resolve play() but stop advancing a muted, detached video.
    // Give its decoder an on-screen box without painting over the app canvas.
    if (!this.el.isConnected) {
      this.el.style.cssText = "position:fixed;left:0;bottom:0;width:1px;height:1px;opacity:0;pointer-events:none";
      this.el.inert = true;
      this.el.setAttribute("aria-hidden", "true");
      (document.body || document.documentElement).append(this.el);
    }
    this.el.play().catch(error => {
      if (this.closed || attempt !== this.playAttempt) return;
      this.started = false;
      if (error.name === "NotAllowedError" && !this.el.muted) {
        this.el.muted = true;
        this.sync();
      } else {
        this.wantPlay = false;
        this.problem = String(error);
      }
      this.wake();
    });
    this.schedule();
  }

  play() {
    if (this.closed) return;
    if (this.el.ended) {
      this.el.currentTime = 0;
      this.started = false;
    }
    this.problem = undefined;
    this.wantPlay = true;
    this.sync();
  }
  pause() { this.wantPlay = false; this.sync(); }
  presentation(visible, reduced) {
    this.visible = visible;
    this.reduced = reduced;
    this.sync();
  }
  muted(value) { this.el.muted = value; this.sync(); }
  seek(seconds) {
    if (this.closed) return;
    // Seeking clears the native ended flag before the queued ended event can
    // reconcile intent. A subsequent play() must issue a new native request.
    if (this.el.ended) {
      this.started = false;
      this.wantPlay = false;
    }
    const duration = this.el.duration;
    this.el.currentTime = Math.min(seconds, Number.isFinite(duration) ? duration : seconds);
  }
  rate(value) { this.el.defaultPlaybackRate = value; this.el.playbackRate = value; }
  volume(value) { this.el.volume = value; }
  loop(value) { this.el.loop = value; }

  // Copy once per newly presented picture. A paused or unchanged frame does
  // not allocate a new Rust bitmap or upload a replacement texture.
  frame() {
    const { videoWidth: w, videoHeight: h } = this.el;
    if (this.closed || !this.fresh || this.el.seeking || this.el.readyState < 2 || !w || !h) return undefined;
    if (w !== this.canvas.width) this.canvas.width = w;
    if (h !== this.canvas.height) this.canvas.height = h;
    this.ctx.drawImage(this.el, 0, 0);
    const data = this.ctx.getImageData(0, 0, w, h);
    this.fresh = false;
    return data;
  }

  state() {
    if (this.closed) return "closed";
    if (this.el.error || this.problem) return "failed";
    if (this.el.ended) return "ended";
    if (this.waiting && !this.el.paused) return "buffering";
    return this.el.readyState < 2 ? "loading" : "ready";
  }
  error() { return this.el.error?.message || this.problem; }
  position() { return this.el.currentTime; }
  duration() { return this.el.duration; }
  isMuted() { return this.el.muted; }
  wantsPlayback() { return this.wantPlay && !this.closed; }
  isPlaying() { return !this.el.paused && !this.el.ended && !this.closed; }
  currentRate() { return this.el.playbackRate; }
  currentVolume() { return this.el.volume; }

  close() {
    if (this.closed) return;
    this.closed = true;
    ++this.playAttempt;
    this.controller.abort();
    this.cancelFrame();
    this.el.pause();
    this.el.removeAttribute("src");
    this.el.load();
    this.el.remove();
    if (this.blobUrl) URL.revokeObjectURL(this.blobUrl);
    this.canvas.width = this.canvas.height = 0;
    this.wake = null;
  }
}
