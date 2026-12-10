"""Optional Novalab session panel. No network, database access or persistent handlers."""
bl_info = {"name": "Novalab Return", "author": "Novalab", "version": (0, 1, 0),
           "blender": (3, 5, 0), "location": "3D View > Sidebar > Novalab",
           "category": "Import-Export"}

import bpy
import os
import tempfile
import sys
from pathlib import Path

NOVALAB_KIND = None
NOVALAB_FOLDER = None


def available(operator):
    try:
        operator.get_rna_type()
        return True
    except (RuntimeError, KeyError, AttributeError):
        return False


def export_selected(context, kind, path):
    if kind == "blend":
        return bpy.ops.wm.save_as_mainfile(filepath=str(path), copy=True, relative_remap=False)
    if context.mode != "OBJECT":
        raise ValueError("Passez en mode Objet.")
    if not context.selected_objects or any(o.type != "MESH" for o in context.selected_objects):
        raise ValueError("Sélectionnez uniquement les maillages à exporter.")
    if kind == "stl":
        if available(bpy.ops.wm.stl_export):
            return bpy.ops.wm.stl_export(filepath=str(path), export_selected_objects=True,
                                         global_scale=1.0, forward_axis="Y", up_axis="Z")
        return bpy.ops.export_mesh.stl(filepath=str(path), use_selection=True,
                                       global_scale=1.0, use_scene_unit=False, axis_forward="Y", axis_up="Z")
    if kind == "ply":
        if available(bpy.ops.wm.ply_export):
            return bpy.ops.wm.ply_export(filepath=str(path), export_selected_objects=True,
                                         global_scale=1.0)
        return bpy.ops.export_mesh.ply(filepath=str(path), use_selection=True, global_scale=1.0)
    if kind == "obj":
        return bpy.ops.wm.obj_export(filepath=str(path), export_selected_objects=True,
                                     export_materials=False, global_scale=1.0)
    raise ValueError("Format non pris en charge.")


class NOVALAB_OT_return(bpy.types.Operator):
    bl_idname = "novalab.export_revision"
    bl_label = "Préparer une révision"
    directory: bpy.props.StringProperty(subtype="DIR_PATH")
    kind: bpy.props.EnumProperty(items=[
        ("stl", "STL", "Maillages sélectionnés"),
        ("ply", "PLY", "Maillages sélectionnés"),
        ("obj", "OBJ", "Géométrie sans matériaux"),
        ("blend", "BLEND", "Copie de la scène complète")])

    def invoke(self, context, event):
        context.window_manager.fileselect_add(self)
        return {"RUNNING_MODAL"}

    def execute(self, context):
        folder = Path(self.directory)
        if not folder.is_absolute() or not folder.is_dir():
            self.report({"ERROR"}, "Choisissez un dossier local protégé existant.")
            return {"CANCELLED"}
        # Unique directory, no overwrite of an existing project or revision.
        try:
            target = Path(tempfile.mkdtemp(prefix="novalab-revision-", dir=str(folder)))
            path = target / ("revision." + self.kind)
            result = export_selected(context, self.kind, path)
            if "FINISHED" not in result or not path.is_file() or path.stat().st_size == 0:
                raise RuntimeError("Export incomplet.")
        except Exception as exc:
            self.report({"ERROR"}, str(exc))
            return {"CANCELLED"}
        self.report({"INFO"}, "Révision exportée : " + str(path))
        return {"FINISHED"}


class NOVALAB_OT_send(bpy.types.Operator):
    bl_idname = "novalab.send_revision"
    bl_label = "Envoyer à Novalab"
    bl_description = "Préparer un retour dans le format choisi, sans remplacer le fichier source"
    kind: bpy.props.EnumProperty(items=[("stl", "STL", ""), ("ply", "PLY", ""), ("obj", "OBJ", ""), ("blend", "BLEND", "")])

    def execute(self, context):
        folder, kind = NOVALAB_FOLDER, self.kind
        if folder is None or kind not in {"stl", "ply", "obj", "blend"}:
            self.report({"ERROR"}, "Session Novalab indisponible.")
            return {"CANCELLED"}
        destination = folder / ("return." + kind)
        if destination.exists():
            self.report({"ERROR"}, "Retour déjà préparé pour ce format. Examinez-le dans Novalab avant un nouveau transfert.")
            return {"CANCELLED"}
        try:
            # Write to a private temporary directory and publish only a completed file.
            with tempfile.TemporaryDirectory(prefix="return-", dir=str(folder)) as temp:
                path = Path(temp) / ("revision." + kind)
                result = export_selected(context, kind, path)
                if "FINISHED" not in result or not path.is_file() or not 0 < path.stat().st_size <= 8 * 1024**3:
                    raise RuntimeError("Export incomplet ou trop volumineux.")
                # Windows rename refuses an existing destination.
                if destination.exists():
                    raise RuntimeError("Retour déjà préparé.")
                os.rename(path, destination)
        except Exception as exc:
            self.report({"ERROR"}, str(exc))
            return {"CANCELLED"}
        self.report({"INFO"}, "Retour prêt. Cliquez sur Examiner le retour Blender dans Novalab.")
        return {"FINISHED"}


class NOVALAB_PT_return(bpy.types.Panel):
    bl_label = "Novalab"
    bl_idname = "NOVALAB_PT_return"
    bl_space_type = "VIEW_3D"
    bl_region_type = "UI"
    bl_category = "Novalab"

    def draw(self, context):
        layout = self.layout
        layout.label(text="Retour vers Novalab")
        layout.label(text="Sélectionnez les maillages.")
        if NOVALAB_KIND is not None:
            layout.operator("novalab.send_revision", text="Envoyer au format d’origine").kind = NOVALAB_KIND
            for kind in ("stl", "ply", "obj", "blend"):
                if kind != NOVALAB_KIND:
                    layout.operator("novalab.send_revision", text="Envoyer en " + kind.upper()).kind = kind
            layout.separator()
            layout.label(text="Autres exports manuels")
        for kind in ("stl", "ply", "obj", "blend"):
            layout.operator("novalab.export_revision", text="Exporter " + kind.upper()).kind = kind
        layout.label(text="Vérifiez unités et géométrie.")
        layout.label(text="Comparez le fichier dans Novalab.")
        layout.label(text="Aucune association automatique.")


CLASSES = (NOVALAB_OT_return, NOVALAB_OT_send, NOVALAB_PT_return)


def register():
    for cls in CLASSES:
        bpy.utils.register_class(cls)


def unregister():
    for cls in reversed(CLASSES):
        bpy.utils.unregister_class(cls)
