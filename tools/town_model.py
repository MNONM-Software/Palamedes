"""Makes `examples/assets/town.glb`: blender -b --python tools/town_model.py"""
import os

import bpy
import numpy as np

SIDE = 64
bpy.ops.wm.read_factory_settings(use_empty=True)


def material(name, color, pixels=None, rough=0.9):
    made = bpy.data.materials.new(name)
    made.use_nodes = True
    shader = made.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (*color, 1)
    shader.inputs["Roughness"].default_value = rough
    if pixels is not None:
        image = bpy.data.images.new(name, SIDE, SIDE)
        image.pixels.foreach_set(np.dstack([pixels, np.ones((SIDE, SIDE))]).astype(np.float32).ravel())
        image.pack()
        node = made.node_tree.nodes.new("ShaderNodeTexImage")
        node.image = image
        made.node_tree.links.new(node.outputs[0], shader.inputs["Base Color"])
    return made


def bricks():
    y, x = np.mgrid[0:SIDE, 0:SIDE]
    row = y // 8
    joint = (y % 8 == 0) | ((x + row % 2 * 8) % 16 == 0)
    tone = np.random.default_rng(1).uniform(0.8, 1, (8, 5))[row, (x + row % 2 * 8) // 16]
    return np.where(joint[..., None], 0.7, tone[..., None] * np.array([0.66, 0.34, 0.24]))


def grass():
    tone = np.random.default_rng(2).uniform(0.75, 1, (SIDE, SIDE, 1))
    return tone * np.array([0.42, 0.5, 0.26])


def model(name, parts):
    """`parts` are (material, corners of each face), with one image for every 2 meters."""
    points, faces, places, which, slots = [], [], [], [], []
    for made, corners in parts:
        if made not in slots:
            slots.append(made)
        a, b, c = (np.array(corner, float) for corner in corners[:3])
        axis = int(np.argmax(np.abs(np.cross(b - a, c - a))))
        u, v = [(1, 2), (0, 2), (0, 1)][axis]
        faces.append(range(len(points), len(points) + len(corners)))
        points += corners
        places += [value for corner in corners for value in (corner[u] / 2, corner[v] / 2)]
        which.append(slots.index(made))
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(points, [], faces)
    for made in slots:
        mesh.materials.append(made)
    mesh.polygons.foreach_set("material_index", which)
    mesh.uv_layers.new().data.foreach_set("uv", places)
    mesh.update()
    bpy.context.collection.objects.link(bpy.data.objects.new(name, mesh))


def box(made, x0, x1, y0, y1, z0, z1, top=None):
    a, b, c, d = (x0, y0), (x1, y0), (x1, y1), (x0, y1)
    walls = [(made, [(*p, z0), (*q, z0), (*q, z1), (*p, z1)]) for p, q in ((a, b), (b, c), (c, d), (d, a))]
    return [*walls, (top or made, [(*p, z1) for p in (a, b, c, d)])]


brick = material("brick", (1, 1, 1), bricks())
paint = material("tint_paint", (0.9, 0.9, 0.9))
glass = material("glass", (0.02, 0.03, 0.04), rough=0.1)
leaf = material("leaf", (0.09, 0.16, 0.05))
model("floor", [(material("grass", (1, 1, 1), grass()), [(-40, -40, 0), (40, -40, 0), (40, 40, 0), (-40, 40, 0)])])
windows = [part for x in (-3, 1.4) for part in box(glass, x, x + 1.6, -4.05, -4, 1, 2.4)]
model("house", [*box(brick, -4, 4, -4, 4, 0, 3), *box(paint, -4.3, 4.3, -4.3, 4.3, 3, 3.6), *windows])
model("house_far", box(paint, -4.3, 4.3, -4.3, 4.3, 0, 3.6))
tops = [(np.cos(t) * 1.6, np.sin(t) * 1.6, 1.4) for t in np.arange(8) * np.pi / 4]
crown = [(leaf, [p, q, (0, 0, 6)]) for p, q in zip(tops, tops[1:] + tops[:1])]
model("tree", [*box(brick, -0.2, 0.2, -0.2, 0.2, 0, 1.6), *crown])

path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../examples/assets/town.glb")
bpy.ops.export_scene.gltf(filepath=os.path.normpath(path), export_format="GLB", export_image_format="AUTO")
