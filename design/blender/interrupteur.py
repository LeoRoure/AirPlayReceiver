"""L'interrupteur à glissière et sa LED. Rend ui/art/interrupteur.webp (une bande d'images) et led.webp.

blender -b --factory-startup --python design/blender/interrupteur.py -- [essai]

1 unité = 1 mm. La platine fait 100 x 36 mm, soit 200 x 72 px CSS. Chaque image de la bande est un cran
de la course, avec ses vraies ombres : le CSS ne fait que passer de l'une à l'autre.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from studio import *  # noqa: E402,F403

FRAMES = 4 if DRAFT else 16
SCALE = 6  # px par mm : net jusqu'à 300 % d'échelle Windows
scene = start(100 * SCALE, 36 * SCALE, 160)
scene.render.film_transparent = True
ALL, STUDIO = collection("Interrupteur"), collection("Studio")

plate_mat = grain(material("Platine sablee", (.060, .062, .067), 1), (5, 5, 5), (.40, .58), .35)
knob_mat = grain(material("Curseur", (.30, .305, .315), 1, Anisotropic=.5), (1.2, 9, 9), (.28, .42), .25)
well_mat = grain(material("Fond", (.010, .010, .011), 0), (4, 4, 4), (.55, .75), .2)
mark = material("Repere", (.75, .75, .73), 0, .5)
steel = material("Acier", (.22, .22, .23), 1, .3)
off = material("Lentille", (.030, .026, .022), 0, .12, Coat_Weight=1, Coat_Roughness=.04)

# ---------------------------------------------------------------- platine, 100 x 36, percée
SLOT_X, SLOT_W, SLOT_H, KNOB_W = -9.5, 68, 17, 25
LED_X = 39
plate = slab("Platine", ALL, plate_mat, (99, 35, 6), 1.5, (0, 0, 0))


def cut(shape):
    shape.hide_render = shape.hide_viewport = True
    b = plate.modifiers.new("Percage", "BOOLEAN")
    b.object, b.operation, b.solver = shape, "DIFFERENCE", "EXACT"


cut(slab("Outil lumiere", ALL, well_mat, (SLOT_W, SLOT_H, 12), 1.2, (SLOT_X, 0, 0)))
cut(slab("Outil LED", ALL, well_mat, (4.2, 4.2, 12), 2.09, (LED_X, 0, 0)))
add_bevel(plate, .45, 3)
slab("Fond", ALL, well_mat, (SLOT_W + 4, SLOT_H + 4, 1), 1, (SLOT_X, 3.2, 0))
# deux rails et les crans de fin de course, au fond de la lumière
for z in (-4.2, 4.2):
    slab("Rail", ALL, steel, (SLOT_W - 2, .9, .8), .2, (SLOT_X, 2.5, z), .15)
for i in range(17):
    slab("Cran", ALL, plate_mat, (.7, 3.6, .7), .15, (SLOT_X + (i - 8) * 3.9, 2.5, 0), .1)

# ---------------------------------------------------------------- curseur strié
TRAVEL = SLOT_W - KNOB_W - 1.2
knob = bpy.data.objects.new("GRP_Curseur", None)
ALL.objects.link(knob)
slab("Curseur corps", ALL, knob_mat, (KNOB_W, SLOT_H - 1.2, 7), .9, (0, -1.2, 0), .5, parent=knob)
for i in range(-3, 4):
    slab("Strie", ALL, knob_mat, (1.5, SLOT_H - 2.4, 2.6), .3, (i * 3.0, -5.2, 0), .45, parent=knob)
slab("Repere", ALL, mark, (.55, SLOT_H - 5, .1), .1, (0, -6.53, 0), parent=knob)

# ---------------------------------------------------------------- LED, une lentille au fond de son perçage
slab("LED bague", ALL, well_mat, (4.6, 4.6, 1), 2.29, (LED_X, 2.4, 0))
bpy.ops.mesh.primitive_uv_sphere_add(radius=1.45, segments=48, ring_count=24, location=(LED_X, -.9, 0))
bulb = bpy.context.object
bulb.name = "SM_LED"
bulb.scale.y = .7
bpy.ops.object.shade_smooth()
bulb.data.materials.append(off)

# ---------------------------------------------------------------- studio
softbox("Boite haute", STUDIO, (-30, -90, 130), (0, 0, 0), (150, 50), 420000)
softbox("Contre", STUDIO, (90, -60, -50), (0, 0, 0), (20, 90), 40000, (.95, .97, 1))
softbox("Face", STUDIO, (-60, -190, 30), (0, 0, 0), (60, 60), 160000, (1, .985, .96))
ambient(.06)
cam = bpy.data.objects.new("CAM_Face", bpy.data.cameras.new("CAM_Face"))
STUDIO.objects.link(cam)
scene.camera = cam
cam.data.type, cam.data.ortho_scale, cam.data.clip_end = "ORTHO", 100, 1000
cam.location, cam.rotation_euler = (0, -200, 0), (math.radians(90), 0, 0)

strip = []
for i in range(FRAMES):
    knob.location.x = SLOT_X + TRAVEL * (i / (FRAMES - 1) - .5)
    strip.append(render())
save("interrupteur", np.vstack(strip), 90)

# La LED allumée, avec la lumière qu'elle jette dans son perçage : ambre puis vert, sur 12 x 12 mm.
r = scene.render
r.use_border = r.use_crop_to_border = True
r.border_min_x, r.border_max_x = (LED_X + 50 - 6) / 100, (LED_X + 50 + 6) / 100
r.border_min_y, r.border_max_y = 12 / 36, 24 / 36
lights = []
for name, color in (("ambre", (1, .36, .045)), ("verte", (.42, .95, .55))):
    bulb.data.materials[0] = glow("LED " + name, 1.15, color=color)
    lights.append(render())
save("led", np.vstack(lights), 95)
print("BORDS", [p.shape for p in lights], "course", TRAVEL)
bulb.data.materials[0] = off
r.use_border = False
keep("interrupteur.blend")
