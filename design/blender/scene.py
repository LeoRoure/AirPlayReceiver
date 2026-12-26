"""L'iPhone et le moniteur, en trois-quarts sur un plan mat. Rend ui/art/scene-*.webp (fond transparent).

blender -b --factory-startup --python design/blender/scene.py -- [essai] [envol]

Avec `envol`, rend les poses de l'iPhone qui décolle (ui/art/envol) au lieu de la scène.
"""
import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from studio import *  # noqa: E402,F403
from mathutils import Matrix  # noqa: E402

scene = start(1920, 924, 128)
PHONE, PC, STUDIO, ON = map(collection, ("iPhone", "Moniteur", "Studio", "Allume"))

# ---------------------------------------------------------------- matières
sandblast = grain(material("Aluminium sable", (.36, .365, .375), 1), (15, 15, 15), (.34, .54), .55)
dark_alu = grain(material("Aluminium sombre", (.13, .133, .14), 1), (15, 15, 15), (.36, .56), .55)
titanium = grain(material("Titane brosse", (.25, .24, .23), 1, Anisotropic=.5), (60, 60, 4), (.26, .40), .06)
seam = material("Joint", (.02, .02, .02), 0, .6)
black = material("Verre noir", (.004, .004, .005), 0, .16, Coat_Weight=.5, Coat_Roughness=.05)
glass_pc = grain(material("Verre depoli", (.006, .0065, .0075), 0), (70, 70, 70), (.26, .32), .03, smudge=.12)
glass_phone = grain(material("Verre iPhone", (.005, .0055, .0065), 0), (70, 70, 70), (.16, .22), .01, smudge=.18)
hole = material("Creux", (.0015, .0015, .0015), 0, .8, Specular_IOR_Level=.05)
steel = material("Vis", (.30, .30, .31), 1, .25)
lens = material("Objectif", (.004, .006, .014), 0, .04, Coat_Weight=1, Coat_Roughness=.02)
rubber = material("Caoutchouc", (.012, .012, .013), 0, .75)
floor = grain(material("Plan mat", (.010, .0105, .0115), 0, Specular_IOR_Level=.14), (7, 7, 7), (.52, .66), .10)


def group(name, at, turn, col):
    e = bpy.data.objects.new("GRP_" + name, None)
    e.location, e.rotation_euler = at, [math.radians(a) for a in turn]
    col.objects.link(e)
    return e


# ---------------------------------------------------------------- moniteur, 35 x 22 cm
W, H, BASE = 35, 22, 6.8
pc = group("Moniteur", (12.5, 5, 0), (0, 0, -31), PC)
Z = BASE + H / 2
slab("Moniteur coque", PC, sandblast, (W, H, 1.5), .55, (0, 0, Z), .12, parent=pc)
slab("Moniteur dos", PC, sandblast, (24, 12, 2.6), 1.2, (0, 1.9, Z - 1), .3, parent=pc)
slab("Moniteur verre", PC, black, (W - .7, H - 3.0, .10), .28, (0, -.75, Z + 1.15), .03, parent=pc)
slab("Moniteur dalle", PC, glass_pc, (W - 1.7, H - 4.0, .04), .10, (0, -.79, Z + 1.15), parent=pc)
rows = [(side * (3.2 + .34 * i + (.17 if j % 2 else 0)), BASE + .72 + .29 * j) for side in (-1, 1) for i in range(37) for j in range(4)]
perforation("Moniteur haut-parleurs", PC, hole, rows, .088, -.752, parent=pc)
slab("Moniteur temoin", PC, hole, (.9, .14, .02), .069, (0, -.75, BASE + 1.15), parent=pc)
slab("Moniteur aeration", PC, hole, (.10, 10, .5), .04, (-W / 2, .1, Z), parent=pc)
slab("Moniteur charniere", PC, dark_alu, (7, 4.2, 1.4), .3, (0, 3.6, Z - 3), .12, parent=pc)
slab("Moniteur bras", PC, sandblast, (5.6, 15.5, .9), .25, (0, 4.6, 7.9), .12, turn=(-7, 0, 0), parent=pc)
slab("Moniteur pied", PC, sandblast, (17, 13, .75), .6, (0, 2.4, .42), .10, turn=(-90, 0, 0), parent=pc)
slab("Moniteur semelle", PC, rubber, (16.4, 12.4, .1), .5, (0, 2.4, .03), turn=(-90, 0, 0), parent=pc)

# ---------------------------------------------------------------- iPhone, incliné de 35° sur une cale usinée
LEAN = 35
c, s = math.cos(math.radians(LEAN)), math.sin(math.radians(LEAN))
PHONE_AT, YAW = (-17.5, -9, 0), 27
lift = 7.5 * s + .41 * c
stand = group("Cale", PHONE_AT, (0, 0, YAW), PHONE)
phone = group("iPhone", (PHONE_AT[0], PHONE_AT[1], lift + .02), (LEAN - 90, 0, YAW), PHONE)
part = dict(parent=phone)
slab("iPhone chassis", PHONE, titanium, (7.2, 15, .82), 1.18, (0, 0, 0), .14, **part)
slab("iPhone verre", PHONE, black, (6.92, 14.72, .06), 1.05, (0, -.41, 0), .025, **part)
slab("iPhone dalle", PHONE, glass_phone, (6.56, 14.36, .02), .88, (0, -.436, 0), **part)
slab("iPhone ecouteur", PHONE, hole, (1.5, .07, .02), .034, (0, -.442, 7.27), **part)
slab("iPhone ilot", PHONE, hole, (2.0, .58, .02), .289, (0, -.456, 6.62), **part)
slab("iPhone objectif", PHONE, lens, (.33, .33, .03), .164, (.66, -.458, 6.62), .01, **part)
for side, z, h in ((-1, 3.9, .62), (-1, 2.5, 1.1), (-1, 1.1, 1.1), (1, 2.0, 1.75)):
    slab("iPhone bouton", PHONE, titanium, (.16, h, .30), .07, (side * 3.60, 0, z), .03, **part)
for side in (-1, 1):
    for z in (-5.4, 5.4):
        slab("iPhone antenne", PHONE, seam, (.02, .10, .80), .009, (side * 3.598, 0, z), **part)
# tranche du bas : haut-parleurs, port, vis
below = dict(turn=(90, 0, 0), parent=phone)
perforation("iPhone haut-parleurs", PHONE, hole, [(side * (1.25 + .29 * i), 0) for side in (-1, 1) for i in range(5)], .082, 0, at=(0, 0, -7.503), **below)
slab("iPhone port", PHONE, hole, (.92, .27, .01), .134, (0, 0, -7.5), **below)
for side in (-1, 1):
    slab("iPhone vis", PHONE, steel, (.15, .15, .012), .074, (side * .78, 0, -7.5), **below)

profile = [(-2.0, 0), (4.2, 0), (4.2, 0), (-2.0, 0)]
back = lambda y: lift - .41 * c + (y - .41 * s) * s / c - .03  # noqa: E731
profile = [(-2.0, .02), (4.2, .02), (4.2, back(4.2)), (-2.0, back(-2.0))]
half = 2.5
verts = [(x, y, z) for x in (-half, half) for y, z in profile]
mesh_object("Cale", PHONE, dark_alu, verts, [(0, 1, 2, 3), (7, 6, 5, 4)] + [(i, (i + 1) % 4, (i + 1) % 4 + 4, i + 4) for i in range(4)], bevel=.10, parent=stand)


# ---------------------------------------------------------------- image recopiée
def wallpaper(w=656, h=1436):
    y, x = np.mgrid[0:h, 0:w] / h
    img = np.array([.46, .47, .49]) * (1 - .6 * (1 - y[..., None]) ** 1.2)
    rng = np.random.default_rng(4)
    for i in range(6):
        t = i / 5
        ridge = .50 + .085 * i + sum(
            (.045 - .003 * i) / k ** 1.25 * np.sin(2 * math.pi * k * x * (1.1 + .12 * i) + rng.uniform(0, 6.3)) for k in range(1, 14)
        )
        tone = (1 - t) * np.array([.40, .405, .42]) + t * np.array([.05, .051, .055])
        layer = tone * (1 + .5 * np.clip((y - ridge) / .2, 0, 1)[..., None] * (1 - t))
        edge = np.clip((y - ridge) * h / 1.5, 0, 1)[..., None]
        img = img * (1 - edge) + layer * edge
    return np.clip(img, 0, 1).astype(np.float32)


image = picture("fond", wallpaper())
lit_pc, lit_phone = glow("Image moniteur", 2.3, image), glow("Image iPhone", 1.25, image)
text_mat, dim = glow("Texte", 1.7), glow("Bandes", .006)
font = bpy.data.fonts.load(str(FONT))


def display(parent, mat, z, y, w, h, radius):
    o = slab("Image", ON, mat, (w, h, .002), radius, (0, y, z), parent=parent)
    uv = o.data.uv_layers.new()
    for loop in o.data.loops:
        v = o.data.vertices[loop.vertex_index].co
        uv.data[loop.index].uv = (v.x / w + .5, v.z / h + .5)
    k = h / 14.36
    t = bpy.data.objects.new("TXT_heure", bpy.data.curves.new("heure", "FONT"))
    t.data.body, t.data.font, t.data.size, t.data.align_x = "9:41", font, 2.15 * k, "CENTER"
    t.data.materials.append(text_mat)
    t.location, t.rotation_euler, t.parent = (0, y - .004, z + 3.9 * k), (math.radians(90), 0, 0), parent
    ON.objects.link(t)
    slab("Barre", ON, text_mat, (2.3 * k, .085 * k, .002), .04 * k, (0, y - .004, z - 6.75 * k), parent=parent)


display(phone, lit_phone, 0, -.4485, 6.56, 14.36, .88)
slab("Noir", ON, dim, (W - 1.7, H - 4.0, .002), .10, (0, -.813, Z + 1.15), parent=pc)
display(pc, lit_pc, Z + 1.15, -.818, 6.56 * (H - 4) / 14.36, H - 4.0, .02)

# ---------------------------------------------------------------- studio
bpy.ops.mesh.primitive_plane_add(size=1600)
ground = bpy.context.object
ground.name = "SM_Plan"
ground.data.materials.append(floor)
for col in ground.users_collection:
    col.objects.unlink(ground)
STUDIO.objects.link(ground)

rim = softbox("Boite arriere", STUDIO, (6, 62, 62), (0, 0, 10), (110, 26), 1, (.95, .975, 1))
key = softbox("Boite gauche", STUDIO, (-80, -30, 46), (0, -4, 12), (30, 60), 1, (1, .985, .96))
strip = softbox("Reglette droite", STUDIO, (74, -34, 40), (12, 0, 16), (10, 70), 1)
low = softbox("Rappel bas", STUDIO, (-34, -110, 16), (-14, -26, 4), (40, 18), 1, (.96, .98, 1))
card = softbox("Panneau au sol", STUDIO, (-25, -44, 1.5), (-17.5, -12, 5), (34, 16), 1)  # hors champ : la tranche de l'iPhone s'y reflète
sheen = softbox("Reflet iPhone", STUDIO, (-1, 10, 66), (-17.5, -9, 5), (16, 30), 1)

cam = bpy.data.objects.new("CAM_Trois-quarts", bpy.data.cameras.new("CAM_Trois-quarts"))
STUDIO.objects.link(cam)
scene.camera = cam
cam.data.lens, cam.data.clip_end = 75, 4000
aim, distance, up = Vector((0, 0, 10.9)), 184, math.radians(15)
cam.location = aim + Vector((0, -math.cos(up), math.sin(up))) * distance
cam.rotation_euler = (aim - cam.location).to_track_quat("-Z", "Y").to_euler()

# ---------------------------------------------------------------- rendu
# sol, lueur propre du sol (raccord avec la fenêtre), ambiance, puissances (arrière, gauche, réglette, rappel, panneau, reflet)
THEMES = {
    "sombre": ((.0035, .0037, .0042), (.0048, .0053, .0062), .015, (52000, 30000, 26000, 16000, 5200, 1500)),
    "clair": ((.30, .303, .31), (.56, .565, .58), .30, (30000, 30000, 16000, 12000, 2500, 1500)),
}
height, width = (462, 960) if DRAFT else (924, 1920)
yy, xx = np.mgrid[0:height, 0:width] / np.array([height - 1, width - 1])[:, None, None]
ease = lambda v: v * v * (3 - 2 * v)  # noqa: E731
fade = lambda v, a, b: ease(np.clip((v - a) / (b - a), 0, 1))  # noqa: E731
mask = fade(xx, 0, .20) * fade(1 - xx, 0, .15) * fade(yy, 0, .06) * fade(1 - yy, 0, .26)


def light(theme, level):
    color, own, sky, powers = THEMES[theme]
    b = floor.node_tree.nodes["Principled BSDF"].inputs
    b["Base Color"].default_value = (*color, 1)
    b["Emission Color"].default_value, b["Emission Strength"].default_value = (*own, 1), 1
    ambient(sky)
    for lamp, power in zip((rim, key, strip, low, card, sheen), powers):
        lamp.energy = power * (level if theme == "sombre" else 1)


def takeoff():
    """L'iPhone quitte sa cale et tourne face à l'écran. Chaque pose est cadrée sur lui, dans un carré de CROP cm :
    la première se superpose exactement à la scène, le trajet et l'échelle sont faits par l'interface."""
    CROP, POSES = 17.6, 5 if DRAFT else 28
    folder = ART / "envol"
    folder.mkdir(exist_ok=True)
    scene.render.film_transparent = scene.render.use_persistent_data = True
    ON.hide_render = True
    for o in [*PC.objects, *STUDIO.objects, *stand.children]:
        o.visible_camera = False
    bpy.context.view_layer.update()
    eye = cam.matrix_world.copy()
    start_at, start_turn = phone.matrix_world.to_translation(), phone.matrix_world.to_quaternion()
    end_turn = (eye.to_quaternion().to_matrix() @ Matrix.Rotation(math.radians(-90), 3, "X")).to_quaternion()
    seen = eye.inverted() @ start_at
    depth = -seen.z
    wide = depth * 36 / cam.data.lens  # largeur vue à la distance de l'iPhone
    print("BORDS depart", [round(v, 5) for v in (.5 + seen.x / wide, .5 - seen.y / wide * 1920 / 924, CROP / wide)])
    phone.rotation_mode = "QUATERNION"
    cam.data.lens = 36 * depth / CROP
    for i in range(POSES):
        t = i / (POSES - 1)
        here = Vector((seen.x * (1 - t), seen.y * (1 - t), seen.z))
        phone.location, phone.rotation_quaternion = eye @ here, start_turn.slerp(end_turn, t)
        cam.data.shift_x, cam.data.shift_y = here.x / CROP, here.y / CROP
        size = round(420 + 780 * t) if i < POSES - 1 else 1440
        scene.render.resolution_x = scene.render.resolution_y = size
        for theme in ["sombre"] if DRAFT else THEMES:
            light(theme, .68 + .32 * t)
            save(f"envol/{theme}-{i:02}", render(), 90)


if "envol" in sys.argv:
    scene.render.resolution_percentage = 100
    scene.cycles.samples = 24 if DRAFT else 64
    takeoff()
    sys.exit()

for theme in THEMES:
    if DRAFT and theme == "clair" and "clair" not in sys.argv:
        continue
    # veille ; la même sans l'iPhone, pour le décollage ; actif : l'iPhone est devenu la fenêtre vidéo
    for state, level in (("veille", .68), ("vide", .68), ("actif", 1)):
        light(theme, level)
        ON.hide_render = state != "actif"
        for o in [*phone.children, *(o for o in ON.objects if o.parent == phone)]:
            o.hide_render = state != "veille"
        pixels = render()
        # tramage : sans lui, l'ombre du sol se découpe en bandes sur 8 bits
        noise = np.random.default_rng(1).triangular(-1, 0, 1, (height, width))
        pixels[..., 3] = np.where(mask < 1, np.clip(mask + noise * 5 / 255, 0, 1), 1)
        pixels[..., :3] += noise[..., None] * .8 / 255
        print("BORDS", theme, state, (pixels[[4, 4, 230, 230, -5], [100, -60, 5, -6, 480], :3] * 255).round().astype(int).tolist())
        if DRAFT:  # aperçu posé sur le fond de la fenêtre
            pixels[..., :3] = pixels[..., :3] * mask[..., None] + np.array([17, 18, 20]) / 255 * (1 - mask[..., None])
            pixels[..., 3] = 1
        save(f"scene-{theme}-{state}", pixels, 96)

ON.hide_render = False
for o in phone.children:
    o.hide_render = False
keep("scene.blend")
