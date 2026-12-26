"""Outils communs aux deux scènes : matières, formes, lumières, rendu. 1 unité = 1 cm (scène) ou 1 mm (interrupteur)."""
import math
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Vector

ROOT = Path(__file__).resolve().parents[2]
ART = ROOT / "ui" / "art"
DRAFT = "essai" in sys.argv
FONT = next(Path(bpy.utils.resource_path("LOCAL")).glob("datafiles/fonts/Inter*"))


def start(width, height, samples):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    r = scene.render
    r.engine = "CYCLES"
    r.resolution_x, r.resolution_y, r.resolution_percentage = width, height, 50 if DRAFT and width > 1000 else 100
    r.image_settings.file_format = "PNG"
    scene.cycles.samples = samples // 4 if DRAFT else samples
    scene.cycles.use_denoising = scene.cycles.denoising_use_gpu = True
    scene.view_settings.view_transform = "Standard"
    scene.world = bpy.data.worlds.new("Studio")
    scene.world.use_nodes = True
    prefs = bpy.context.preferences.addons["cycles"].preferences
    for kind in ("OPTIX", "CUDA", "ONEAPI"):
        try:
            prefs.compute_device_type = kind
        except TypeError:
            continue
        prefs.get_devices()
        if any(d.type == kind for d in prefs.devices):
            for d in prefs.devices:
                d.use = d.type == kind
            scene.cycles.device = "GPU"
            break
    return scene


def ambient(strength, color=(.92, .96, 1)):
    n = bpy.context.scene.world.node_tree.nodes["Background"].inputs
    n["Color"].default_value, n["Strength"].default_value = (*color, 1), strength


def collection(name):
    c = bpy.data.collections.new("COL_" + name)
    bpy.context.scene.collection.children.link(c)
    return c


def material(name, color, metallic=0.0, rough=0.4, **more):
    m = bpy.data.materials.new("MAT_" + name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"].inputs
    b["Base Color"].default_value = (*color, 1)
    b["Metallic"].default_value, b["Roughness"].default_value = metallic, rough
    for key, value in more.items():
        b[key.replace("_", " ")].default_value = value
    return m


def grain(m, scale, rough, bump, detail=3, smudge=0.0):
    """Sablage ou brossage : le bruit fait varier la rugosité et creuse le relief. `smudge` ajoute des traces larges."""
    n, l = m.node_tree.nodes, m.node_tree.links
    b = n["Principled BSDF"].inputs
    coord, mapping, noise = n.new("ShaderNodeTexCoord"), n.new("ShaderNodeMapping"), n.new("ShaderNodeTexNoise")
    ramp, relief = n.new("ShaderNodeMapRange"), n.new("ShaderNodeBump")
    mapping.inputs["Scale"].default_value = scale
    noise.inputs["Scale"].default_value, noise.inputs["Detail"].default_value = 1, detail
    ramp.inputs["From Min"].default_value, ramp.inputs["From Max"].default_value = .3, .7
    ramp.inputs["To Min"].default_value, ramp.inputs["To Max"].default_value = rough
    relief.inputs["Strength"].default_value, relief.inputs["Distance"].default_value = bump, .01
    l.new(coord.outputs["Object"], mapping.inputs["Vector"])
    l.new(mapping.outputs["Vector"], noise.inputs["Vector"])
    l.new(noise.outputs["Fac"], ramp.inputs["Value"])
    l.new(noise.outputs["Fac"], relief.inputs["Height"])
    l.new(relief.outputs["Normal"], b["Normal"])
    value = ramp.outputs["Result"]
    if smudge:
        wide, add = n.new("ShaderNodeTexNoise"), n.new("ShaderNodeMath")
        wide.inputs["Scale"].default_value, wide.inputs["Detail"].default_value = .16, 6
        add.operation = "MULTIPLY_ADD"
        add.inputs[1].default_value = smudge
        l.new(coord.outputs["Object"], wide.inputs["Vector"])
        l.new(wide.outputs["Fac"], add.inputs[0])
        l.new(value, add.inputs[2])
        value = add.outputs[0]
    l.new(value, b["Roughness"])
    return m


def glow(name, strength, image=None, color=(1, 1, 1)):
    m = bpy.data.materials.new("MAT_" + name)
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    n.clear()
    e, out = n.new("ShaderNodeEmission"), n.new("ShaderNodeOutputMaterial")
    e.inputs["Color"].default_value, e.inputs["Strength"].default_value = (*color, 1), strength
    if image:
        t, c = n.new("ShaderNodeTexImage"), n.new("ShaderNodeTexCoord")
        t.image = image
        l.new(c.outputs["UV"], t.inputs["Vector"])
        l.new(t.outputs["Color"], e.inputs["Color"])
    l.new(e.outputs[0], out.inputs[0])
    return m


def mesh_object(name, col, mat, verts, faces, at=(0, 0, 0), bevel=0.0, parent=None, sharp=40):
    mesh = bpy.data.meshes.new("SM_" + name)
    mesh.from_pydata(verts, [], faces)
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()
    mesh.shade_smooth()
    mesh.set_sharp_from_angle(angle=math.radians(sharp))
    mesh.materials.append(mat)
    o = bpy.data.objects.new("SM_" + name, mesh)
    col.objects.link(o)
    o.location, o.parent = at, parent
    if bevel:
        add_bevel(o, bevel)
    return o


def add_bevel(o, width, segments=4):
    b = o.modifiers.new("Chanfrein", "BEVEL")
    b.width, b.segments, b.limit_method, b.angle_limit = width, segments, "ANGLE", math.radians(40)
    b.harden_normals = True


def slab(name, col, mat, size, radius, at, bevel=0.0, turn=(0, 0, 0), parent=None):
    """Plaque aux coins arrondis, face vers -Y. `turn` en degrés."""
    w, h, d = size
    n, pts = 20, []
    for cx, cz, a0 in ((1, 1, 0), (-1, 1, 90), (-1, -1, 180), (1, -1, 270)):
        for i in range(n + 1):
            a = math.radians(a0 + 90 * i / n)
            pts.append((cx * (w / 2 - radius) + radius * math.cos(a), cz * (h / 2 - radius) + radius * math.sin(a)))
    k = len(pts)
    verts = [(x, -d / 2, z) for x, z in pts] + [(x, d / 2, z) for x, z in pts]
    faces = [tuple(range(k)), tuple(range(2 * k - 1, k - 1, -1))]
    faces += [(i, i + k, (i + 1) % k + k, (i + 1) % k) for i in range(k)]
    o = mesh_object(name, col, mat, verts, faces, at, bevel, parent)
    o.rotation_euler = [math.radians(a) for a in turn]
    return o


def perforation(name, col, mat, points, radius, y, parent=None, turn=(0, 0, 0), at=(0, 0, 0)):
    """Grille percée : un seul maillage de petits disques sombres, face vers -Y."""
    verts, faces = [], []
    for x, z in points:
        k = len(verts)
        verts += [(x + radius * math.cos(a * math.pi / 6), y, z + radius * math.sin(a * math.pi / 6)) for a in range(12)]
        faces.append(tuple(range(k, k + 12)))
    o = mesh_object(name, col, mat, verts, faces, at, 0, parent)
    o.rotation_euler = [math.radians(a) for a in turn]
    return o


def softbox(name, col, at, target, size, power, color=(1, 1, 1)):
    data = bpy.data.lights.new("LGT_" + name, "AREA")
    data.shape, data.size, data.size_y, data.energy, data.color = "RECTANGLE", *size, power, color
    o = bpy.data.objects.new("LGT_" + name, data)
    o.location = at
    o.rotation_euler = (Vector(target) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    col.objects.link(o)
    return data


def picture(name, pixels, linear=False):
    """Image Blender depuis un tableau numpy (haut en premier)."""
    h, w, depth = pixels.shape
    img = bpy.data.images.new(name, w, h, alpha=depth == 4)
    rgba = np.ones((h, w, 4), np.float32)
    rgba[..., :depth] = pixels
    img.pixels.foreach_set(rgba[::-1].ravel())
    return img


def save(name, pixels, quality=92):
    img = picture(name, np.clip(pixels, 0, 1))
    img.file_format = "WEBP"
    img.save(filepath=str(ART / f"{name}.webp"), quality=quality)


def render():
    """Rend l'image et la renvoie en tableau RGBA (haut en premier)."""
    path = Path(bpy.app.tempdir) / "rendu.png"
    bpy.context.scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    img = bpy.data.images.load(str(path))
    w, h = img.size
    pixels = np.empty(w * h * 4, np.float32)
    img.pixels.foreach_get(pixels)
    bpy.data.images.remove(img)
    return pixels.reshape(h, w, 4)[::-1].copy()


def keep(name):
    if not DRAFT:
        bpy.ops.file.pack_all()
        bpy.context.preferences.filepaths.save_version = 0
        bpy.ops.wm.save_as_mainfile(filepath=str(Path(__file__).with_name(name)), compress=True)
