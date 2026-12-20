(() => {
  "use strict";

  const hero = document.getElementById("top");
  const canvas = document.getElementById("hero-canvas");
  if (!hero || !canvas) return;

  const context = canvas.getContext("2d");
  if (!context) return;

  const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)");

  const SPACING = 1.7;
  const ROW_SPACING = (SPACING * Math.sqrt(3)) / 2;
  const APEX_HEIGHT = 0.75;
  const CAMERA_HEIGHT = 4;
  const Z_NEAR = 2.5;
  const Z_FAR = 62;

  let width = 0;
  let height = 0;
  let dpr = 1;
  let elapsed = 0;
  let previousFrame = 0;
  let animationFrame = 0;
  let running = false;
  let visible = true;
  let reduced = reduceMotion.matches;
  let resizeObserver = null;
  let intersectionObserver = null;

  function project(x, y, z, cameraX, cameraY, yawCos, yawSin, focal, centerX) {
    const rotatedX = x * yawCos - z * yawSin;
    const rotatedZ = x * yawSin + z * yawCos;
    if (rotatedZ <= 0.2) return null;
    return [
      centerX + (rotatedX - cameraX) * (focal / rotatedZ),
      (cameraY - y) * (focal / rotatedZ),
      rotatedZ
    ];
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

    if (reduced) draw(0);
  }

  function baseRowAlpha(z) {
    const depth = Math.max(0, Math.min(1, (z - Z_NEAR) / (Z_FAR - Z_NEAR)));
    return 0.055 + (1 - depth) * 0.085;
  }

  function draw(time) {
    const focal = height * 1.15;
    const centerX = width * 0.5;
    const cameraX = Math.sin(time * 0.18) * 2.4;
    const cameraY = CAMERA_HEIGHT + Math.sin(time * 0.12) * 0.16;
    const yaw = Math.sin(time * 0.08) * 0.06;
    const yawCos = Math.cos(yaw);
    const yawSin = Math.sin(yaw);
    const jMin = Math.ceil(Z_NEAR / ROW_SPACING);
    const jMax = Math.ceil(Z_FAR / ROW_SPACING);

    context.clearRect(0, 0, width, height);

    for (let j = jMax; j >= jMin; j -= 1) {
      const z = j * ROW_SPACING;
      if (z < Z_NEAR || z > Z_FAR) continue;

      const visibleHalf = ((width * 0.5) * z) / focal;
      const rotationMargin = Math.abs(z * yawSin) + SPACING * 2 + 6;
      const xMin = cameraX - visibleHalf - rotationMargin;
      const xMax = cameraX + visibleHalf + rotationMargin;
      const iMin = Math.floor((xMin - (j * SPACING) / 2) / SPACING) - 1;
      const iMax = Math.ceil((xMax - (j * SPACING) / 2) / SPACING) + 1;
      const alpha = baseRowAlpha(z);

      // Edges on the base plane.
      context.strokeStyle = "rgba(255, 255, 255, " + alpha.toFixed(3) + ")";
      context.lineWidth = 0.6;
      context.beginPath();

      for (let i = iMin; i <= iMax; i += 1) {
        const x = i * SPACING + (j * SPACING) / 2;
        const current = project(
          x,
          0,
          z,
          cameraX,
          cameraY,
          yawCos,
          yawSin,
          focal,
          centerX
        );
        if (!current) continue;

        const neighbors = [
          [i + 1, j],
          [i, j + 1],
          [i + 1, j - 1]
        ];
        for (let n = 0; n < neighbors.length; n += 1) {
          const ni = neighbors[n][0];
          const nj = neighbors[n][1];
          if (nj < jMin || nj > jMax) continue;
          const nz = nj * ROW_SPACING;
          if (nz < Z_NEAR || nz > Z_FAR) continue;
          const nx = ni * SPACING + (nj * SPACING) / 2;
          const neighbor = project(
            nx,
            0,
            nz,
            cameraX,
            cameraY,
            yawCos,
            yawSin,
            focal,
            centerX
          );
          if (!neighbor) continue;
          context.moveTo(current[0], current[1]);
          context.lineTo(neighbor[0], neighbor[1]);
        }
      }
      context.stroke();

      // Sloped edges of the tetrahedral cells.
      if (j < jMax) {
        context.strokeStyle =
          "rgba(255, 255, 255, " + (alpha * 1.55).toFixed(3) + ")";
        context.lineWidth = 0.62;
        context.beginPath();

        for (let i = iMin; i <= iMax; i += 1) {
          const x0 = i * SPACING + (j * SPACING) / 2;
          const x1 = (i + 1) * SPACING + (j * SPACING) / 2;
          const x2 = i * SPACING + ((j + 1) * SPACING) / 2;
          const z2 = (j + 1) * ROW_SPACING;
          if (z2 > Z_FAR) continue;

          const apex = project(
            (x0 + x1 + x2) / 3,
            APEX_HEIGHT,
            (z + z + z2) / 3,
            cameraX,
            cameraY,
            yawCos,
            yawSin,
            focal,
            centerX
          );
          if (!apex) continue;

          const p0 = project(
            x0,
            0,
            z,
            cameraX,
            cameraY,
            yawCos,
            yawSin,
            focal,
            centerX
          );
          const p1 = project(
            x1,
            0,
            z,
            cameraX,
            cameraY,
            yawCos,
            yawSin,
            focal,
            centerX
          );
          const p2 = project(
            x2,
            0,
            z2,
            cameraX,
            cameraY,
            yawCos,
            yawSin,
            focal,
            centerX
          );
          if (p0) {
            context.moveTo(apex[0], apex[1]);
            context.lineTo(p0[0], p0[1]);
          }
          if (p1) {
            context.moveTo(apex[0], apex[1]);
            context.lineTo(p1[0], p1[1]);
          }
          if (p2) {
            context.moveTo(apex[0], apex[1]);
            context.lineTo(p2[0], p2[1]);
          }
        }
        context.stroke();
      }
    }
  }

  function frame(now) {
    if (!running) return;

    const delta = Math.min((now - previousFrame) / 1000, 0.05);
    previousFrame = now;
    elapsed += delta;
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
