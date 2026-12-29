// Ajouté par RYFLOW : ce que l'on voit à travers un verre, dessiné par la carte graphique.
//
// Derrière une carte, il n'y a que le fond de l'écran : trois formes dont on connaît la place.
// Une seule toile les dessine, floues et courbées, pour toutes les cartes à la fois. Sans elle,
// chaque carte demanderait au téléphone de flouter ce qu'elle couvre, à chaque image.
"use strict";
(() => {
  const SOMMETS = `#version 300 es
uniform vec4 boite; uniform vec2 toile; out vec2 p;
void main() {
  p = boite.xy + vec2(gl_VertexID & 1, gl_VertexID >> 1) * boite.zw;
  gl_Position = vec4(p / toile * vec2(2, -2) + vec2(-1, 1), 0, 1);
}`;
  // La lumière : sa largeur, en pixels.
  const LARGEUR = 288;
  const POINTS = `#version 300 es
precision highp float;
#define LARGEUR ${LARGEUR}.
uniform vec4 boite, coins, matiere; uniform vec2 decale; uniform vec3 jour, doigt, reflet, fond, formes[3], teintes[3]; uniform float grain, force;
in vec2 p; out vec4 sortie;
vec3 derriere(vec2 x) {
  vec3 c = fond;
  // Un bord flou est une pente douce, aussi large que le flou.
  float pente = 1.7 / max(matiere.x, .4 / grain);
  for (int i = 2; i >= 0; i--) c = mix(c, teintes[i], 1. / (1. + exp(pente * (distance(x, formes[i].xy) - formes[i].z))));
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
  vec2 pousse = n * matiere.w * bord * 2.6 * (1. - sqrt(1. - t * t)), x = p + decale;
  // Sous le doigt, une goutte grossit ce qu'il y a derrière, et l'éclaire ;
  // très peu dans le noir, où le texte est clair.
  vec2 v = x - doigt.xy;
  float goutte = doigt.z * exp(-dot(v, v) / 6400.);
  pousse += v * goutte;
  // Le bleu tourne plus que le rouge.
  vec3 c = vec3(derriere(x - pousse * .9).r, derriere(x - pousse).g, derriere(x - pousse * 1.1).b);
  c = mix(c, vec3(1), goutte * (fond.g > .5 ? 1.2 : .14));
  // Les couleurs de la matière : leur force, puis leur contraste.
  c = (mix(vec3(dot(c, vec3(.213, .715, .072))), c, matiere.y) - .5) * matiere.z + .5;
  // Plus on regarde le verre de biais, plus il renvoie la lumière : le bord en
  // garde un voile, et brille là où il fait face au jour.
  float face = dot(n, jour.xy), voile = t * t * t * (.12 + .5 * pow(max(face, 0.), 3.) + .22 * pow(max(-face, 0.), 6.));
  c = mix(c, vec3(1), voile * jour.z);
  // Une lumière traverse le verre pendant que la page défile.
  c = mix(c, vec3(1), clamp(reflet.z * (1. - distance(p, boite.xy + reflet.xy) * 2. / LARGEUR), 0., 1.));
  sortie = vec4(clamp(c, 0., 1.), 1) * clamp(.5 - d * grain, 0., 1.) * force;
}`;
  const MARGE = 240;
  const calme = matchMedia("(prefers-reduced-transparency: reduce), (prefers-contrast: more), (forced-colors: active)");
  // Une application qui se passe du verre n'a rien à courber.
  const sobre = () => document.querySelector("[data-glass=false]");
  const sage = matchMedia("(prefers-reduced-motion: reduce)");
  const cadre = document.createElement("div"), toile = document.createElement("canvas");
  cadre.setAttribute("aria-hidden", "true");
  cadre.style.cssText = "position:absolute;inset:0;z-index:-1;overflow:hidden;overflow:clip;pointer-events:none";
  toile.style.cssText = "position:absolute;left:0;top:0";
  cadre.append(toile);
  const gl = toile.getContext("webgl2", { alpha: true, antialias: false, depth: false });
  if (!gl) return;
  // Un Android sans carte graphique, comme un émulateur, imite le verre avec son processeur : il
  // chauffe, puis se fige. Le verre y est donc opaque, et cette toile rend sa mémoire.
  const carte = gl.getExtension("WEBGL_debug_renderer_info"), nom = String(gl.getParameter(carte ? carte.UNMASKED_RENDERER_WEBGL : gl.RENDERER));
  if (/Android/.test(navigator.userAgent) && /swiftshader|llvmpipe|softpipe|software/i.test(nom)) {
    document.documentElement.dataset.glass = "false";
    const rendre = gl.getExtension("WEBGL_lose_context");
    return void (rendre && rendre.loseContext());
  }

  let ou, grain = 1, haut = 0, avant = "", fin = 0, tourne = false, verres = [], blocs = new Map(), rangees = new Map(), gonfle = null, perdu = false;
  // Le doigt : où il est, quel verre il touche, et une force qui va vers son but comme un ressort.
  const doigt = { x: 0, y: 0, x0: 0, y0: 0, verre: null, force: 0, elan: 0, but: 0, heure: 0 };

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
    gl.enable(gl.SCISSOR_TEST);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    ou = Object.fromEntries(["boite", "toile", "coins", "decale", "jour", "doigt", "fond", "formes", "teintes", "grain", "force", "matiere", "reflet"].map((n) => [n, gl.getUniformLocation(programme, n)]));
    return true;
  }

  const couleur = (texte) => (texte.match(/[\d.]+/g) || []).slice(0, 3).map((n) => n / 255);

  // Les trois formes, telles que les styles les ont calculées : rien n'est écrit deux fois.
  function lireFond() {
    const style = getComputedStyle(document.body, "::before"), l = parseFloat(style.width), h = parseFloat(style.height);
    // Un thème très contrasté retire les formes : il n'y a plus rien à courber.
    if (style.content === "none") return null;
    const formes = [...style.backgroundImage.matchAll(/([\d.]+)px at ([\d.]+)% ([\d.]+)%, (rgb\([^)]*\))/g)];
    if (formes.length !== 3) return null;
    return {
      hauteur: h,
      fond: couleur(getComputedStyle(document.body).backgroundColor),
      formes: formes.flatMap(([, r, x, y]) => [(x * l) / 100, (y * h) / 100, r * 0.99]),
      teintes: formes.flatMap((f) => couleur(f[4])),
    };
  }

  // Un verre dans un autre, dans une fenêtre ou posé sur une image n'a pas le fond derrière lui,
  // et une rangée glisse avant que la toile la suive : ceux-là gardent le flou des styles.
  const AILLEURS = ".r-glass, .r-dialog, .r-stack, .r-scroll, [popover]";
  const compter = () => {
    verres = [...document.querySelectorAll(".r-glass:not([data-material=solid])")].filter((v) => {
      const autour = v.parentElement.closest(AILLEURS);
      return !autour || (autour.matches(".r-scroll") && !autour.parentElement.closest(AILLEURS) && getComputedStyle(v).getPropertyValue("--refraction") > 0);
    });
    blocs = new Map(verres.map((v) => [v, v.closest("[data-neuf] > *") || v]));
    const avant = rangees;
    rangees = new Map();
    for (const r of verres.map((v) => v.closest(".r-scroll")))
      if (r) rangees.set(r, avant.get(r) || { x: r.scrollLeft, force: 1 });
  };

  // Le navigateur montre une rangée qui glisse avant que la toile la suive : plus
  // elle va vite, moins ses verres courbent, et la courbure revient à l'arrêt.
  function suivre(ms) {
    let vif = false;
    for (const [r, su] of rangees) {
      const vitesse = Math.abs(r.scrollLeft - su.x) / Math.max(ms, 4);
      su.x = r.scrollLeft;
      su.force = Math.min(1, su.force + ms / 220, Math.max(0, 1.1 - vitesse * 3));
      vif ||= su.force < 1;
    }
    return vif;
  }

  // Le verre gonfle un peu sous le doigt et se laisse tirer, du même ressort que la goutte.
  function gonfler() {
    if (!doigt.force && !doigt.but) {
      if (gonfle) gonfle.cancel();
      return void (gonfle = null);
    }
    const v = doigt.verre, cote = Math.max(v.offsetWidth, v.offsetHeight, 1);
    const tire = (n) => (Math.tanh(n / 90) * 9 * doigt.force).toFixed(2) + "px";
    const pose = {
      scale: String(1 + doigt.force * Math.min(0.03, 14 / cote)),
      translate: tire(doigt.x - doigt.x0) + " " + tire(doigt.y - doigt.y0),
    };
    if (!gonfle) {
      gonfle = v.animate([pose, pose], { duration: 1, fill: "both" });
      gonfle.pause();
    } else gonfle.effect.setKeyframes([pose, pose]);
  }

  function dessiner() {
    // Ce que `toucher.js` a dû retirer à un appareil trop lent.
    const allege = document.documentElement.dataset.allege || 0;
    const retire = calme.matches || allege > 2 || sobre();
    // Un écran sans carte vide la toile sans la cacher : la cacher rendrait sa mémoire à la carte
    // graphique, pour la redemander à l'écran suivant.
    const vide = !verres.length;
    if (vide && !retire && !cadre.hidden && document.documentElement.dataset.toile === "ronds") {
      if (avant !== "vide") {
        gl.scissor(0, 0, toile.width, toile.height);
        gl.clearColor(0, 0, 0, 0);
        gl.clear(gl.COLOR_BUFFER_BIT);
      }
      return void (avant = "vide");
    }
    const fond = retire || vide ? null : lireFond();
    cadre.hidden = !fond;
    // Les styles savent alors qu'ils n'ont plus à flouter. Sur un fond uni, il n'y a rien à flouter non plus.
    const etat = fond ? "ronds" : retire || vide ? "" : "uni";
    if ((document.documentElement.dataset.toile || "") !== etat) {
      if (etat) document.documentElement.dataset.toile = etat;
      else delete document.documentElement.dataset.toile;
    }
    if (!fond) return void (avant = "");
    const corps = document.body.getBoundingClientRect(), large = document.documentElement.clientWidth;
    // Toujours la même taille, même sur un écran court : en changer ferait réserver et rendre
    // sa mémoire à la carte graphique à chaque changement d'écran. Ce qui dépasse est coupé.
    const hauteur = Math.ceil(fond.hauteur) + 2 * MARGE;
    // La toile avance avec la page, et ne change de place que quand l'écran en sort.
    if (corps.top + haut > 0 || corps.top + haut + hauteur < innerHeight || haut > Math.max(0, corps.height - hauteur))
      haut = Math.max(0, Math.min(Math.round(-corps.top - MARGE), Math.floor(corps.height - hauteur)));
    const y0 = corps.top + haut, x0 = corps.left;
    const boites = [];
    for (const v of verres) {
      const b = v.getBoundingClientRect();
      if (!b.width || b.bottom < y0 || b.top > y0 + hauteur || b.right < 0 || b.left > large) continue;
      const s = getComputedStyle(v), bloc = blocs.get(v);
      // Une carte qui arrive en fondu amène sa courbure avec elle.
      const clair = s.opacity * (bloc === v ? 1 : getComputedStyle(bloc).opacity);
      if (!clair) continue;
      const coins = [s.borderTopLeftRadius, s.borderTopRightRadius, s.borderBottomRightRadius, s.borderBottomLeftRadius].map(parseFloat);
      const [a, c, d, e] = coins, trop = Math.min(1, b.width / (a + c), b.width / (d + e), b.height / (a + e), b.height / (c + d));
      const r = v.closest(".r-scroll"), k = r && r.getBoundingClientRect();
      const coupe = r ? [k.left - x0, k.top - y0, k.width, k.height, rangees.get(r).force * clair] : [0, 0, large, hauteur, clair];
      // La même lumière que le filet des styles : son angle n'est écrit qu'une fois.
      // Elle tourne pendant que le verre traverse l'écran, sauf dans une rangée, où les styles s'en chargent.
      const chemin = sage.matches ? 0.5 : Math.min(1, Math.max(0, (innerHeight - b.top) / (innerHeight + b.height)));
      const angle = ((r ? parseFloat(getComputedStyle(v, "::before").getPropertyValue("--angle")) : -15 - 60 * chemin) * Math.PI) / 180;
      const jour = [Math.sin(angle), -Math.cos(angle), s.getPropertyValue("--reflection") * s.getPropertyValue("--eclat")].map((n) => n || 0);
      // Dans une rangée, les styles floutent déjà : la toile n'ajoute que la courbure.
      const lu = (nom) => parseFloat(s.getPropertyValue(nom)) || 0;
      const reflet = r || allege > 1 ? [0, 0, 0] : [16 + (b.width - 32) * chemin, 272 - 256 * chemin, lu("--dynamic_light") * lu("--eclat") * 1.3];
      const matiere = r ? [0, 1, 1, 1] : [lu("--blur"), lu("--sature"), lu("--contraste"), allege > 1 ? 0 : lu("--refraction")];
      boites.push([b.left - x0, b.top - y0, b.width, b.height, ...coins.map((n) => n * trop), v === doigt.verre ? doigt.force : 0, ...coupe, ...jour, ...matiere, ...reflet]);
    }
    const net = allege > 0 ? 1 : Math.min(devicePixelRatio || 1, 2);
    const vu = JSON.stringify([boites, x0, y0, haut, large, hauteur, net, fond, doigt.force && [doigt.x, doigt.y]]);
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
    gl.scissor(0, 0, L, H);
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
      gl.uniform4fv(ou.coins, b.slice(4, 8));
      gl.uniform3f(ou.doigt, doigt.x, doigt.y, b[8]);
      // Une rangée coupe ses verres à ses bords.
      const [x, y, l, h, force] = b.slice(9);
      gl.scissor(Math.round(x * net), Math.round(H - (y + h) * net), Math.round(l * net), Math.round(h * net));
      gl.uniform1f(ou.force, force);
      gl.uniform3fv(ou.jour, b.slice(14, 17));
      gl.uniform4fv(ou.matiere, b.slice(17, 21));
      gl.uniform3fv(ou.reflet, b.slice(21));
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    }
  }

  // Un ressort calculé par petits pas : la même souplesse à 60 ou 120 images par seconde.
  function ressort(heure) {
    let reste = Math.max(0, Math.min(0.05, (heure - doigt.heure) / 1000));
    doigt.heure = heure;
    const glisse = suivre(reste * 1000);
    for (; reste > 0; reste -= 0.004) {
      doigt.elan += ((doigt.but - doigt.force) * 260 - doigt.elan * 17) * 0.004;
      doigt.force += doigt.elan * 0.004;
    }
    const vif = Math.abs(doigt.but - doigt.force) > 0.002 || Math.abs(doigt.elan) > 0.02;
    if (!vif) [doigt.force, doigt.elan] = [doigt.but, 0];
    gonfler();
    return vif || glisse;
  }

  // Rien ne tourne quand rien ne bouge.
  function image(heure) {
    const vif = ressort(heure);
    if (!perdu) dessiner();
    if ((vif || performance.now() < fin) && !perdu) requestAnimationFrame(image);
    else tourne = false;
  }
  function reveiller() {
    fin = performance.now() + 500;
    if (tourne || perdu) return;
    tourne = true;
    doigt.heure = performance.now();
    requestAnimationFrame(image);
  }
  function toucher(e) {
    // Toucher un verre posé sur un autre fait réagir celui qui les porte.
    const verre = e.isPrimary && !calme.matches && !sage.matches && !sobre() && verres.find((v) => v.contains(e.target));
    if (!verre) return;
    if (verre !== doigt.verre && gonfle) {
      gonfle.cancel();
      gonfle = null;
    }
    Object.assign(doigt, { x: e.clientX, y: e.clientY, x0: e.clientX, y0: e.clientY, verre, but: 0.55 });
    reveiller();
  }
  function lacher() {
    if (!doigt.but) return;
    doigt.but = 0;
    reveiller();
  }
  const revoir = () => (compter(), reveiller());

  if (!preparer()) return;
  document.body.style.position = "relative";
  document.body.append(cadre);
  toile.addEventListener("webglcontextlost", (e) => (e.preventDefault(), (perdu = true), (cadre.hidden = true), delete document.documentElement.dataset.toile));
  toile.addEventListener("webglcontextrestored", () => ((perdu = !preparer()), (avant = ""), reveiller()));
  // Le glissement d'une rangée ne remonte pas jusqu'à la page : on l'écoute en descendant.
  addEventListener("scroll", reveiller, { passive: true, capture: true });
  addEventListener("resize", reveiller);
  // Une arrivée plus lente que prévu : le verre se redessine une fois en place.
  addEventListener("animationend", reveiller);
  addEventListener("pointerdown", toucher, { passive: true });
  addEventListener("pointermove", (e) => doigt.but && e.isPrimary && (Object.assign(doigt, { x: e.clientX, y: e.clientY }), reveiller()), { passive: true });
  // Un doigt qui fait défiler la page donne `pointercancel`.
  for (const nom of ["pointerup", "pointercancel", "blur"]) addEventListener(nom, lacher);
  calme.addEventListener("change", reveiller);
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", reveiller);
  const main = document.querySelector("main");
  new MutationObserver(revoir).observe(main, { childList: true, subtree: true, attributes: true });
  new ResizeObserver(reveiller).observe(main);
  new MutationObserver(reveiller).observe(document.documentElement, { attributes: true, attributeFilter: ["data-allege"] });
  revoir();
})();
