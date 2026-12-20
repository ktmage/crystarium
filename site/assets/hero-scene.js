(() => {
  "use strict";

  const hero = document.getElementById("top");
  const canvas = document.getElementById("hero-canvas");
  if (!hero || !canvas) return;

  const context = canvas.getContext("2d");
  if (!context) return;

  const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
  const FILL = 0.6;
  const viewForward = [
    1 / Math.sqrt(3),
    1 / Math.sqrt(3),
    1 / Math.sqrt(3)
  ];
  const viewUpHint = [0, 1, 0];

  let width = 0;
  let height = 0;
  let dpr = 1;
  let scale = 1;
  let elapsed = 0;
  let previousFrame = 0;
  let animationFrame = 0;
  let running = false;
  let visible = true;
  let reduced = reduceMotion.matches;
  let resizeObserver = null;
  let intersectionObserver = null;

  function dot(a, b) {
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  }

  function cross(a, b) {
    return [
      a[1] * b[2] - a[2] * b[1],
      a[2] * b[0] - a[0] * b[2],
      a[0] * b[1] - a[1] * b[0]
    ];
  }

  function normalize(vector) {
    const length = Math.hypot(vector[0], vector[1], vector[2]) || 1;
    return [vector[0] / length, vector[1] / length, vector[2] / length];
  }

  const viewUp = normalize(
    viewUpHint.map(function (value, index) {
      return value - viewForward[index] * dot(viewUpHint, viewForward);
    })
  );
  const viewRight = normalize(cross(viewUp, viewForward));

  // Build a finite diamond-cubic lattice. Its tetrahedral bonds are the same
  // structural motif as the Flat Tetra mark.
  const CELL_RADIUS = 2;
  const fccBasis = [
    [0, 0, 0],
    [0, 0.5, 0.5],
    [0.5, 0, 0.5],
    [0.5, 0.5, 0]
  ];
  const bondOffsets = [
    [0.25, 0.25, 0.25],
    [0.25, -0.25, -0.25],
    [-0.25, 0.25, -0.25],
    [-0.25, -0.25, 0.25]
  ];
  const nodes = new Map();
  const aSites = [];

  function pointKey(x, y, z) {
    return (
      Math.round(x * 1000) +
      "," +
      Math.round(y * 1000) +
      "," +
      Math.round(z * 1000)
    );
  }

  function addNode(x, y, z) {
    const key = pointKey(x, y, z);
    if (!nodes.has(key)) {
      nodes.set(key, { x: x, y: y, z: z });
    }
  }

  for (let i = -CELL_RADIUS; i <= CELL_RADIUS; i += 1) {
    for (let j = -CELL_RADIUS; j <= CELL_RADIUS; j += 1) {
      for (let k = -CELL_RADIUS; k <= CELL_RADIUS; k += 1) {
        for (let b = 0; b < fccBasis.length; b += 1) {
          const basis = fccBasis[b];
          const ax = i + basis[0];
          const ay = j + basis[1];
          const az = k + basis[2];
          aSites.push([ax, ay, az]);
          addNode(ax, ay, az);
          addNode(ax + 0.25, ay + 0.25, az + 0.25);
        }
      }
    }
  }

  const edgePairs = [];
  for (let a = 0; a < aSites.length; a += 1) {
    const site = aSites[a];
    const fromKey = pointKey(site[0], site[1], site[2]);
    const from = nodes.get(fromKey);
    for (let b = 0; b < bondOffsets.length; b += 1) {
      const offset = bondOffsets[b];
      const toKey = pointKey(
        site[0] + offset[0],
        site[1] + offset[1],
        site[2] + offset[2]
      );
      const to = nodes.get(toKey);
      if (to) edgePairs.push([from, to]);
    }
  }

  let minX = Infinity;
  let maxX = -Infinity;
  let minY = Infinity;
  let maxY = -Infinity;
  let minZ = Infinity;
  let maxZ = -Infinity;
  nodes.forEach(function (node) {
    minX = Math.min(minX, node.x);
    maxX = Math.max(maxX, node.x);
    minY = Math.min(minY, node.y);
    maxY = Math.max(maxY, node.y);
    minZ = Math.min(minZ, node.z);
    maxZ = Math.max(maxZ, node.z);
  });
  const center = [
    (minX + maxX) / 2,
    (minY + maxY) / 2,
    (minZ + maxZ) / 2
  ];

  let projectedMaxX = 0;
  let projectedMaxY = 0;
  let depthMin = Infinity;
  let depthMax = -Infinity;

  nodes.forEach(function (node) {
    node.x -= center[0];
    node.y -= center[1];
    node.z -= center[2];
    const position = [node.x, node.y, node.z];
    node.px = dot(position, viewRight);
    node.py = dot(position, viewUp);
    node.pz = dot(position, viewForward);
    projectedMaxX = Math.max(projectedMaxX, Math.abs(node.px));
    projectedMaxY = Math.max(projectedMaxY, Math.abs(node.py));
    depthMin = Math.min(depthMin, node.pz);
    depthMax = Math.max(depthMax, node.pz);
  });

  const depthSpan = depthMax - depthMin || 1;
  const edges = edgePairs
    .map(function (edge) {
      const depth = (edge[0].pz + edge[1].pz) / 2;
      const depthRatio = (depth - depthMin) / depthSpan;
      return {
        a: edge[0],
        b: edge[1],
        alpha: 0.1 + depthRatio * 0.13
      };
    })
    .sort(function (a, b) {
      return a.b.pz + a.a.pz - (b.a.pz + b.b.pz);
    });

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

    // Cover the whole hero, including the tall mobile layout, with a parallel
    // (orthographic) view of the lattice.
    scale = Math.max(
      (width * FILL) / projectedMaxX,
      (height * FILL) / projectedMaxY
    );

    if (reduced) draw(0);
  }

  function draw(time) {
    const angle = reduced ? 0 : Math.sin(time * 0.12) * 0.08;
    const cos = Math.cos(angle);
    const sin = Math.sin(angle);
    const centerX = width / 2;
    const centerY = height / 2;

    context.clearRect(0, 0, width, height);

    for (let i = 0; i < edges.length; i += 1) {
      const edge = edges[i];
      const ax = edge.a.px * scale;
      const ay = edge.a.py * scale;
      const bx = edge.b.px * scale;
      const by = edge.b.py * scale;
      const x1 = centerX + ax * cos - ay * sin;
      const y1 = centerY - (ax * sin + ay * cos);
      const x2 = centerX + bx * cos - by * sin;
      const y2 = centerY - (bx * sin + by * cos);
      context.strokeStyle =
        "rgba(255, 255, 255, " + edge.alpha.toFixed(3) + ")";
      context.lineWidth = 0.65;
      context.beginPath();
      context.moveTo(x1, y1);
      context.lineTo(x2, y2);
      context.stroke();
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
