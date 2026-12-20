(() => {
  "use strict";

  const hero = document.getElementById("top");
  const canvas = document.getElementById("hero-canvas");
  if (!hero || !canvas) return;

  const context = canvas.getContext("2d");
  if (!context) return;

  const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
  const finePointer = window.matchMedia("(hover: hover) and (pointer: fine)");

  let width = 0;
  let height = 0;
  let dpr = 1;
  let rows = 0;
  let cols = 0;
  let zNear = 2;
  let zFar = 46;
  let xMax = 46;
  let rowDepths = [];
  let columnPositions = [];
  let heights = [];
  let elapsed = 0;
  let previousFrame = 0;
  let animationFrame = 0;
  let running = false;
  let visible = true;
  let reduced = reduceMotion.matches;
  let resizeObserver = null;
  let intersectionObserver = null;

  let pointerTargetX = 0;
  let pointerTargetY = 0;
  let pointerX = 0;
  let pointerY = 0;

  function terrainHeight(x, z, time) {
    const u = x * 0.13;
    const v = z * 0.11;
    const a = Math.sin(u * 2.1 + time * 0.35) * Math.cos(v * 1.7 - time * 0.22);
    const b = Math.sin((u + v) * 2.6 + time * 0.18) * 0.55;
    const c =
      Math.pow(Math.abs(Math.sin(u * 3.3 - v * 2.1 + time * 0.27)), 1.5) *
      0.6;
    return (a + b + c) * 1.15 + 0.4;
  }

  function setupGrid() {
    const compact = width < 720;
    rows = compact ? 78 : 130;
    cols = compact ? 68 : 110;
    zNear = compact ? 1.8 : 2;
    zFar = compact ? 36 : 46;
    xMax = compact ? 42 : 46;

    rowDepths = new Array(rows);
    for (let i = 0; i < rows; i += 1) {
      rowDepths[i] = zNear * Math.pow(zFar / zNear, i / (rows - 1));
    }

    columnPositions = new Array(cols);
    for (let j = 0; j < cols; j += 1) {
      columnPositions[j] = -xMax + (2 * xMax * j) / (cols - 1);
    }

    heights = new Float32Array(rows * cols);
  }

  function resize() {
    const rect = hero.getBoundingClientRect();
    width = Math.max(1, Math.round(rect.width));
    height = Math.max(1, Math.round(rect.height));
    dpr = Math.min(window.devicePixelRatio || 1, width < 720 ? 1.25 : 1.5);

    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    context.setTransform(dpr, 0, 0, dpr, 0, 0);
    context.lineJoin = "round";
    context.lineCap = "round";

    setupGrid();

    if (reduced) draw(0);
  }

  function draw(time) {
    const focal = height * 1.15;
    const centerX = width * 0.5;
    const cameraX = Math.sin(time * 0.12) * 2.2 + pointerX * 2.4;
    const cameraY = 4 + Math.sin(time * 0.09) * 0.25 + pointerY * 0.22;

    context.clearRect(0, 0, width, height);

    for (let i = 0; i < rows; i += 1) {
      const z = rowDepths[i];
      for (let j = 0; j < cols; j += 1) {
        heights[i * cols + j] = terrainHeight(columnPositions[j], z, time);
      }
    }

    // Lines that follow the terrain toward the horizon.
    for (let i = 0; i < rows; i += 1) {
      const z = rowDepths[i];
      context.beginPath();
      for (let j = 0; j < cols; j += 1) {
        const y = heights[i * cols + j];
        const sx = centerX + (columnPositions[j] - cameraX) * (focal / z);
        const sy = (cameraY - y) * (focal / z);
        if (j === 0) context.moveTo(sx, sy);
        else context.lineTo(sx, sy);
      }
      const depthRatio = 1 - i / (rows - 1);
      const alpha = 0.1 + depthRatio * 0.15;
      context.strokeStyle = "rgba(255, 255, 255, " + alpha.toFixed(3) + ")";
      context.lineWidth = 0.65;
      context.stroke();
    }

    // Fainter cross lines make the surface read as a 3D mesh.
    for (let j = 0; j < cols; j += 1) {
      const x = columnPositions[j];
      context.beginPath();
      for (let i = 0; i < rows; i += 1) {
        const z = rowDepths[i];
        const y = heights[i * cols + j];
        const sx = centerX + (x - cameraX) * (focal / z);
        const sy = (cameraY - y) * (focal / z);
        if (i === 0) context.moveTo(sx, sy);
        else context.lineTo(sx, sy);
      }
      context.strokeStyle = "rgba(255, 255, 255, 0.065)";
      context.lineWidth = 0.55;
      context.stroke();
    }
  }

  function frame(now) {
    if (!running) return;

    const delta = Math.min((now - previousFrame) / 1000, 0.05);
    previousFrame = now;
    elapsed += delta;

    pointerX += (pointerTargetX - pointerX) * 0.035;
    pointerY += (pointerTargetY - pointerY) * 0.035;
    draw(elapsed);

    animationFrame = window.requestAnimationFrame(frame);
  }

  function start() {
    if (running || reduced || !visible || document.hidden) return;
    running = true;
    previousFrame = performance.now();
    animationFrame = window.requestAnimationFrame(frame);
  }

  function stop() {
    running = false;
    window.cancelAnimationFrame(animationFrame);
  }

  function updatePointer(event) {
    const rect = hero.getBoundingClientRect();
    pointerTargetX = Math.max(
      -1,
      Math.min(1, ((event.clientX - rect.left) / rect.width) * 2 - 1)
    );
    pointerTargetY = Math.max(
      -1,
      Math.min(1, ((event.clientY - rect.top) / rect.height) * 2 - 1)
    );
  }

  function resetPointer() {
    pointerTargetX = 0;
    pointerTargetY = 0;
  }

  if (finePointer.matches) {
    hero.addEventListener("pointermove", updatePointer, { passive: true });
    hero.addEventListener("pointerleave", resetPointer);
  }

  if ("ResizeObserver" in window) {
    resizeObserver = new ResizeObserver(function () {
      resize();
    });
    resizeObserver.observe(hero);
  }
  window.addEventListener("resize", resize);

  if ("IntersectionObserver" in window) {
    intersectionObserver = new IntersectionObserver(
      function (entries) {
        const entry = entries[0];
        if (!entry) return;
        visible = entry.isIntersecting;
        if (visible) start();
        else stop();
      },
      { threshold: 0 }
    );
    intersectionObserver.observe(hero);
  }

  document.addEventListener("visibilitychange", function () {
    if (document.hidden) stop();
    else start();
  });

  function handleMotionChange() {
    reduced = reduceMotion.matches;
    if (reduced) {
      stop();
      draw(0);
    } else {
      start();
    }
  }

  if (reduceMotion.addEventListener) {
    reduceMotion.addEventListener("change", handleMotionChange);
  }

  resize();
  if (!reduced) start();
})();
