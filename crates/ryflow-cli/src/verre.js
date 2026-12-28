// Ajouté par RYFLOW : le bord d'un verre courbe les formes du fond, calculées par
// la carte graphique. Sans elle, le verre reste celui des styles.
"use strict";
(() => {
  const SOMMETS = `#version 300 es
uniform vec4 boite; uniform vec2 toile; out vec2 p;
void main() {
  p = boite.xy + vec2(gl_VertexID & 1, gl_VertexID >> 1) * boite.zw;
  gl_Position = vec4(p / toile * vec2(2, -2) + vec2(-1, 1), 0, 1);
}`;
  const POINTS = `#version 300 es
precision highp float;
uniform vec4 boite, coins; uniform vec2 decale; uniform vec3 fond, formes[3], teintes[3]; uniform float grain;
in vec2 p; out vec4 sortie;
vec3 derriere(vec2 x) {
  vec3 c = fond;
  for (int i = 2; i >= 0; i--) c = mix(c, teintes[i], clamp((formes[i].z - distance(x, formes[i].xy)) * grain + .5, 0., 1.));
  return c;
}
void main() {
  vec2 moitie = boite.zw * .5, q = p - boite.xy - moitie, a = abs(q);
  float r = q.x < 0. ? (q.y < 0. ? coins.x : coins.w) : (q.y < 0. ? coins.y : coins.z);
  vec2 e = a - moitie + r;
  float d = length(max(e, 0.)) + min(max(e.x, e.y), 0.) - r;
  // Un verre bombé : plat au milieu, de plus en plus penché vers son bord.
  float petit = min(moitie.x, moitie.y), bord = min(34., petit * .7), t = clamp(1. + d / bord, 0., 1.);
  float large = max(r, min(bord * 1.5, petit));
  vec2 f = max(a - moitie + large, 0.), n = f == vec2(0) ? vec2(0) : normalize(f) * sign(q);
  vec2 pousse = n * bord * 2.6 * (1. - sqrt(1. - t * t)), x = p + decale;
  // Le bleu tourne plus que le rouge.
  vec3 c = vec3(derriere(x - pousse * .9).r, derriere(x - pousse).g, derriere(x - pousse * 1.1).b);
  sortie = vec4(c, 1) * clamp(.5 - d * grain, 0., 1.);
}`;
  const MARGE = 240;
  const calme = matchMedia("(prefers-reduced-transparency: reduce), (prefers-contrast: more), (forced-colors: active)");
  const cadre = document.createElement("div"), toile = document.createElement("canvas");
  cadre.setAttribute("aria-hidden", "true");
  cadre.style.cssText = "position:absolute;inset:0;z-index:-1;overflow:hidden;overflow:clip;pointer-events:none";
  toile.style.cssText = "position:absolute;left:0;top:0";
  cadre.append(toile);
  const gl = toile.getContext("webgl2", { alpha: true, antialias: false, depth: false });
  if (!gl) return;

  let ou, grain = 1, haut = 0, avant = "", fin = 0, tourne = false, verres = [], perdu = false;

  function preparer() {
    const programme = gl.createProgram();
    for (const [sorte, texte] of [[gl.VERTEX_SHADER, SOMMETS], [gl.FRAGMENT_SHADER, POINTS]]) {
      const s = gl.createShader(sorte);
      gl.shaderSource(s, texte);
      gl.compileShader(s);
      gl.attachShader(programme, s);
    }
    gl.linkProgram(programme);
    if (!gl.getProgramParameter(programme, gl.LINK_STATUS)) return false;
    gl.useProgram(programme);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    ou = Object.fromEntries(["boite", "toile", "coins", "decale", "fond", "formes", "teintes", "grain"].map((n) => [n, gl.getUniformLocation(programme, n)]));
    return true;
  }

  const couleur = (texte) => (texte.match(/[\d.]+/g) || []).slice(0, 3).map((n) => n / 255);

  // Les trois formes, telles que les styles les ont calculées : rien n'est écrit deux fois.
  function lireFond() {
    const style = getComputedStyle(document.body, "::before"), l = parseFloat(style.width), h = parseFloat(style.height);
    const formes = [...style.backgroundImage.matchAll(/([\d.]+)px at ([\d.]+)% ([\d.]+)%, (rgb\([^)]*\))/g)];
    if (formes.length !== 3) return null;
    return {
      hauteur: h,
      fond: couleur(getComputedStyle(document.body).backgroundColor),
      formes: formes.flatMap(([, r, x, y]) => [(x * l) / 100, (y * h) / 100, r * 0.99]),
      teintes: formes.flatMap((f) => couleur(f[4])),
    };
  }

  // Un verre dans un autre, dans une fenêtre ou dans une rangée qui glisse n'a pas le fond derrière lui.
  const compter = () => {
    verres = [...document.querySelectorAll(".r-glass")].filter(
      (v) => !v.parentElement.closest(".r-glass, .r-dialog, .r-scroll") && getComputedStyle(v).getPropertyValue("--refraction") > 0,
    );
  };

  function dessiner() {
    const fond = calme.matches || !verres.length ? null : lireFond();
    cadre.hidden = !fond;
    if (!fond) return void (avant = "");
    const corps = document.body.getBoundingClientRect(), large = document.documentElement.clientWidth;
    const hauteur = Math.min(Math.ceil(fond.hauteur) + 2 * MARGE, Math.ceil(corps.height));
    // La toile avance avec la page, et ne change de place que quand l'écran en sort.
    if (corps.top + haut > 0 || corps.top + haut + hauteur < innerHeight || haut + hauteur > corps.height)
      haut = Math.max(0, Math.min(Math.round(-corps.top - MARGE), Math.floor(corps.height - hauteur)));
    const y0 = corps.top + haut, x0 = corps.left;
    const boites = [];
    for (const v of verres) {
      const b = v.getBoundingClientRect();
      if (!b.width || b.bottom < y0 || b.top > y0 + hauteur) continue;
      const s = getComputedStyle(v);
      const coins = [s.borderTopLeftRadius, s.borderTopRightRadius, s.borderBottomRightRadius, s.borderBottomLeftRadius].map(parseFloat);
      const [a, c, d, e] = coins, trop = Math.min(1, b.width / (a + c), b.width / (d + e), b.height / (a + e), b.height / (c + d));
      boites.push([b.left - x0, b.top - y0, b.width, b.height, ...coins.map((n) => n * trop)]);
    }
    const net = Math.min(devicePixelRatio || 1, 2);
    const vu = JSON.stringify([boites, x0, y0, haut, large, hauteur, net, fond]);
    if (vu === avant) return;
    avant = vu;
    const [L, H] = [Math.round(large * net), Math.round(hauteur * net)];
    if (toile.width !== L || toile.height !== H) {
      [toile.width, toile.height, grain] = [L, H, net];
      toile.style.width = large + "px";
      toile.style.height = hauteur + "px";
    }
    toile.style.transform = `translateY(${haut}px)`;
    gl.viewport(0, 0, L, H);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.uniform2f(ou.toile, large, hauteur);
    gl.uniform2f(ou.decale, x0, y0);
    gl.uniform1f(ou.grain, grain);
    gl.uniform3fv(ou.fond, fond.fond);
    gl.uniform3fv(ou.formes, fond.formes);
    gl.uniform3fv(ou.teintes, fond.teintes);
    for (const b of boites) {
      gl.uniform4fv(ou.boite, b.slice(0, 4));
      gl.uniform4fv(ou.coins, b.slice(4));
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    }
  }

  // Rien ne tourne quand rien ne bouge.
  function image() {
    if (!perdu) dessiner();
    if (performance.now() < fin && !perdu) requestAnimationFrame(image);
    else tourne = false;
  }
  function reveiller() {
    fin = performance.now() + 500;
    if (tourne || perdu) return;
    tourne = true;
    requestAnimationFrame(image);
  }
  const revoir = () => (compter(), reveiller());

  if (!preparer()) return;
  document.body.style.position = "relative";
  document.body.append(cadre);
  toile.addEventListener("webglcontextlost", (e) => (e.preventDefault(), (perdu = true), (cadre.hidden = true)));
  toile.addEventListener("webglcontextrestored", () => ((perdu = !preparer()), (avant = ""), reveiller()));
  addEventListener("scroll", reveiller, { passive: true });
  addEventListener("resize", reveiller);
  calme.addEventListener("change", reveiller);
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", reveiller);
  const main = document.querySelector("main");
  new MutationObserver(revoir).observe(main, { childList: true, subtree: true, attributes: true });
  new ResizeObserver(reveiller).observe(main);
  revoir();
})();
