#!/usr/bin/env python3
"""Write the mapping models of the fixtures, and what the `mapc` of Xcode makes of one of them.

A mapping model has both versions of its data model in it, as archives of the objects of Xcode's
editor. This makes them from the `contents` of the two versions, so that the fixtures need no work by
hand in Xcode when a model changes. It needs a Mac with Xcode, which also checks the result.

    scripts/make-mapping-models.py
"""

import base64
import plistlib
import subprocess
import xml.etree.ElementTree as ElementTree
from pathlib import Path
from xml.sax.saxutils import escape, quoteattr

FIXTURES = Path(__file__).resolve().parent.parent / "fixtures"

TYPES = {
    "Integer 16": 100, "Integer 32": 200, "Integer 64": 300, "Decimal": 400, "Double": 500,
    "Float": 600, "String": 700, "Boolean": 800, "Date": 900, "Binary": 1000, "UUID": 1100,
    "URI": 1200, "Transformable": 1800,
}
RULES = {"No Action": 0, "Nullify": 1, "Cascade": 2, "Deny": 3}

NAMED = ["XDUMLNamedElementImp", "XDUMLElementImp"]
SPACE = ["XDUMLNamespaceImp", *NAMED]
ABOVE = {
    "NSConstantValueExpression": ["NSExpression"],
    "NSFunctionExpression": ["NSExpression"],
    "NSKeyPathExpression": ["NSFunctionExpression", "NSExpression"],
    "NSKeyPathSpecifierExpression": ["NSExpression"],
    "NSMutableArray": ["NSArray"],
    "NSMutableDictionary": ["NSDictionary"],
    "NSVariableExpression": ["NSExpression"],
    "XDModelPackage": ["XDUMLPackageImp", *SPACE],
    "XDPMAttribute": ["XDPMProperty", "XDUMLPropertyImp", *NAMED],
    "XDPMEntity": ["XDUMLClassImp", "XDUMLClassifierImp", *SPACE],
    "XDPMModel": ["XDModel"],
    "XDPMRelationship": ["XDPMProperty", "XDUMLPropertyImp", *NAMED],
    "XDUMLGeneralizationImp": NAMED,
    "XDUMLPropertyImp": NAMED,
    "XDUMLStereotypeImp": ["XDUMLClassImp", "XDUMLClassifierImp", *SPACE],
}


class Archive:
    """What `NSKeyedArchiver` writes."""

    def __init__(self):
        self.objects = ["$null"]
        self.known = {}

    def add(self, value):
        self.objects.append(value)
        return plistlib.UID(len(self.objects) - 1)

    def value(self, value):
        """The place of a plain value. The place itself is one already."""
        if isinstance(value, plistlib.UID):
            return value
        if value is None:
            return plistlib.UID(0)
        key = (type(value), value)
        if key not in self.known:
            self.known[key] = self.add(value)
        return self.known[key]

    def fill(self, place, name, **fields):
        if name not in self.known:
            classes = [name, *ABOVE.get(name, []), "NSObject"]
            self.known[name] = self.add({"$classname": name, "$classes": classes})
        self.objects[place.data] = {**fields, "$class": self.known[name]}
        return place

    def object(self, name, **fields):
        return self.fill(self.add(None), name, **fields)

    def list(self, items, name="NSMutableArray"):
        return self.object(name, **{"NS.objects": [self.value(it) for it in items]})

    def map(self, entries):
        keys, values = map(list, zip(*entries.items())) if entries else ([], [])
        keys, values = [[self.value(it) for it in side] for side in (keys, values)]
        return self.object("NSMutableDictionary", **{"NS.keys": keys, "NS.objects": values})

    def finish(self, root):
        archive = {
            "$version": 100000, "$archiver": "NSKeyedArchiver", "$top": {"root": root},
            "$objects": self.objects,
        }
        return base64.b64encode(plistlib.dumps(archive, fmt=plistlib.FMT_BINARY)).decode()


def is_yes(element, name):
    return element.get(name) == "YES"


def bucket(archive, name, entries):
    return {
        f"XDBucketFor{name}storage": archive.map(entries),
        f"XDBucketFor{name}wasEncoded": archive.value("YES"),
    }


def links_bucket(archive, name, links):
    return {
        f"XDBucketFor{name}storage": archive.list(links),
        f"XDBucketFor{name}wasEncoded": archive.value("YES"),
        f"XDBucketFor{name}ordered": archive.value("ordered"),
        f"XDBucketFor{name}duplicates": archive.value("duplicates"),
    }


def groups(archive, owner, all_settings):
    """The settings of an object, in groups that the editor calls stereotypes."""
    made = {}
    for group, settings in all_settings.items():
        place = archive.add(None)
        properties = {
            name: archive.object(
                "XDUMLPropertyImp", _name=archive.value(name), _owner=place,
                _default=archive.value(value), _visibility=0)
            for name, value in settings.items()
        }
        made[group] = archive.fill(
            place, "XDUMLStereotypeImp", _name=archive.value(group), _owner=owner, _visibility=0,
            **bucket(archive, "OwnedAttributes", properties))
    return bucket(archive, "Stereotypes", made)


def of_property(archive, element):
    return {
        "XD_PPSK_elementID": element.get("elementID"),
        "XD_PPSK_isIndexed": False,
        "XD_PPSK_isOptional": is_yes(element, "optional"),
        "XD_PPSK_isSpotlightIndexed": False,
        "XD_PPSK_isStoredInTruthFile": False,
        "XD_PPSK_isTransient": is_yes(element, "transient"),
        "XD_PPSK_userInfo": archive.map({}),
        "XD_PPSK_versionHashModifier": element.get("versionHashModifier"),
    }


def of_attribute(element):
    return {
        "XD_PAttK_allowsExternalBinaryDataStorage": is_yes(element, "allowsExternalBinaryDataStorage"),
        "XD_PAttK_attributeType": TYPES[element.get("attributeType")],
        "XD_PAttK_defaultValueAsString": element.get("defaultValueString"),
        "XD_PAttK_maxValueString": element.get("maxValueString"),
        "XD_PAttK_minValueString": element.get("minValueString"),
        "XD_PAttK_regularExpressionString": element.get("regularExpressionString"),
        "XD_PAttK_valueTransformerName": element.get("valueTransformerName"),
    }


def model_archive(contents):
    """One version of a data model, as the editor keeps it."""
    archive = Archive()
    model, package = archive.add(None), archive.add(None)
    elements = {it.get("name"): it for it in ElementTree.parse(contents).getroot().iter("entity")}
    entities = {name: archive.add(None) for name in elements}
    kinds = ("attribute", "relationship")
    properties = {
        name: {it.get("name"): (it, archive.add(None)) for it in entity if it.tag in kinds}
        for name, entity in elements.items()
    }
    links = {
        (parent, name): archive.object(
            "XDUMLGeneralizationImp", _general=entities[parent], _specific=entities[name],
            _owner=entities[name], _visibility=0)
        for name, entity in elements.items() for parent in [entity.get("parentEntity")] if parent
    }
    for name, entity in elements.items():
        for own, (element, place) in properties[name].items():
            settings = {"XD_PPropStereotype": of_property(archive, element)}
            if element.tag == "attribute":
                kind = "XDPMAttribute"
                settings["XD_PAtt_Stereotype"] = of_attribute(element)
            else:
                kind = "XDPMRelationship"
                inverse = properties[element.get("inverseEntity")][element.get("inverseName")]
                settings["XD_PR_Stereotype"] = {
                    "XD_PRK_deleteRule": RULES[element.get("deletionRule")],
                    "XD_PRK_destination": entities[element.get("destinationEntity")],
                    "XD_PRK_inverseRelationship": inverse[1],
                    "XD_PRK_isToMany": is_yes(element, "toMany"),
                    "XD_PRK_maxCount": int(element.get("maxCount", 0)),
                    "XD_PRK_minCount": int(element.get("minCount", 0)),
                    "XD_PRK_ordered": is_yes(element, "ordered"),
                }
            archive.fill(
                place, kind, _name=archive.value(own), _owner=entities[name], _visibility=0,
                **groups(archive, place, settings))
        unique = entity.iter("uniquenessConstraint")
        unique = [[it.get("value") for it in constraint] for constraint in unique]
        settings = {
            "XDPMCompoundIndexes": archive.list([]),
            "XDPMUniquenessConstraints": archive.list([archive.list(it) for it in unique]),
            "XD_PSK_elementID": entity.get("elementID"),
            "XD_PSK_entityClassName": entity.get("representedClassName"),
            "XD_PSK_fetchRequestsArray": archive.list([]),
            "XD_PSK_isAbstract": is_yes(entity, "isAbstract"),
            "XD_PSK_userInfo": archive.map({}),
            "XD_PSK_versionHashModifier": entity.get("versionHashModifier"),
        }
        above = [link for (_, child), link in links.items() if child == name]
        below = [link for (parent, _), link in links.items() if parent == name]
        archive.fill(
            entities[name], "XDPMEntity", _name=archive.value(name), _owner=package, _visibility=0,
            _isAbstract=False, **links_bucket(archive, "Generalizations", above),
            **links_bucket(archive, "Specializations", below),
            **groups(archive, entities[name], {"XD_PStereotype": settings}),
            **bucket(archive, "OwnedAttributes", {k: it[1] for k, it in properties[name].items()}))
    archive.fill(
        package, "XDModelPackage", _name=archive.value(""), _xd_owningModel=model, _visibility=0,
        **bucket(archive, "Classes", entities), **bucket(archive, "DataTypes", {}),
        **bucket(archive, "Interfaces", {}), **bucket(archive, "Packages", {}))
    archive.fill(
        model, "XDPMModel", _xd_rootPackage=package, _xd_comments=archive.list([]),
        _configurationsByName=archive.map({}), _modelVersionIdentifier=archive.value(""))
    return archive.finish(model)


def constant(value):
    return lambda it: it.object(
        "NSConstantValueExpression", NSExpressionType=0, NSConstantValue=it.value(value))


def variable(name):
    return lambda it: it.object(
        "NSVariableExpression", NSExpressionType=2, NSVariable=it.value(name))


def path(name):
    def write(it):
        key = it.object("NSKeyPathSpecifierExpression", NSExpressionType=10, NSKeyPath=it.value(name))
        return it.object(
            "NSKeyPathExpression", NSExpressionType=4, NSOperand=variable("source")(it),
            NSSelectorName=it.value("valueForKeyPath:"), NSArguments=it.list([key]))
    return write


def function(on, selector, *arguments):
    return lambda it: it.object(
        "NSFunctionExpression", NSExpressionType=4, NSOperand=on(it),
        NSSelectorName=it.value(selector),
        NSArguments=it.list([argument(it) for argument in arguments], "NSArray"))


def write_mapping(output, old, new, mappings):
    """`mappings` are the old and the new entity, and what is not the usual."""
    elements = {it.get("name"): it for it in ElementTree.parse(new).getroot().iter("entity")}

    def all_properties(name):
        if name is None:
            return []
        entity = elements[name]
        own = [it for it in entity if it.tag in ("attribute", "relationship")]
        return all_properties(entity.get("parentEntity")) + own

    objects = []

    def write(kind, number, attributes, relationships):
        lines = [f'    <object type="XDDEV{kind}" id="z{number}">']
        for name, (of_type, value) in attributes.items():
            lines.append(f'        <attribute name="{name}" type="{of_type}">{escape(value)}</attribute>')
        for name, (of_type, destination, numbers) in relationships.items():
            ids = quoteattr(" ".join(f"z{it}" for it in numbers))
            lines.append(
                f'        <relationship name="{name}" type="{of_type}" '
                f'destination="XDDEV{destination}" idrefs={ids}></relationship>')
        objects.append("\n".join([*lines, "    </object>"]))

    numbers = iter(range(2, 10_000))
    of_model = []
    for order, (source, destination, special) in enumerate(mappings, 1):
        number = next(numbers)
        of_model.append(number)
        lists = {"attribute": [], "relationship": []}
        for element in all_properties(destination):
            place, name = next(numbers), element.get("name")
            lists[element.tag].append(place)
            attributes = {"name": ("string", name)}
            value = special.get("values", {}).get(name)
            if element.tag == "relationship":
                # With a 1, Xcode does not use an expression in the document.
                attributes["autogenerateexpression"] = ("bool", "0" if callable(value) else "1")
            value = {"valueexpressiondata": value} if callable(value) else value or {}
            for key, it in value.items():
                archive = Archive()
                attributes[key] = ("binary", archive.finish(it(archive))) if callable(it) else ("string", it)
            owner = {"entitymapping": ("1/1", "ENTITYMAPPING", [number])}
            write(f"{element.tag.upper()}MAPPING", place, attributes, owner)
        attributes = {
            "autogenerateexpression": ("bool", special.get("makes_request", "1")),
            "mappingtypename": ("string", "Undefined"),
            "mappingnumber": ("int16", str(order)),
        }
        names = {"sourcename": source, "destinationname": destination, **special.get("texts", {})}
        attributes |= {key: ("string", text) for key, text in names.items() if text}
        if "info" in special:
            archive = Archive()
            attributes["userinfodata"] = ("binary", archive.finish(archive.map(special["info"])))
        write("ENTITYMAPPING", number, attributes, {
            "mappingmodel": ("1/1", "MAPPINGMODEL", [1]),
            "attributemappings": ("0/0", "ATTRIBUTEMAPPING", lists["attribute"]),
            "relationshipmappings": ("0/0", "RELATIONSHIPMAPPING", lists["relationship"]),
        })
    models = {}
    for name, contents in (("source", old), ("destination", new)):
        models[f"{name}modelpath"] = ("string", str(contents.parent.relative_to(output.parent)))
        models[f"{name}modeldata"] = ("binary", model_archive(contents))
    write("MAPPINGMODEL", 1, models, {"entitymappings": ("0/0", "ENTITYMAPPING", of_model)})
    output.mkdir(exist_ok=True)
    text = "\n".join([
        '<?xml version="1.0"?>',
        '<!DOCTYPE database SYSTEM "file:///System/Library/DTDs/CoreData.dtd">',
        "",
        "<database>",
        "    <databaseInfo>",
        "        <version>134481920</version>",
        "        <UUID>5E0E3A0F-7B0E-4B7C-9D43-0C6A0C8C1E11</UUID>",
        f"        <nextObjectID>{next(numbers)}</nextObjectID>",
        "        <metadata>",
        '            <plist version="1.0"><dict/></plist>',
        "        </metadata>",
        "    </databaseInfo>",
        *objects,
        "</database>",
        "",
    ])
    (output / "xcmapping.xml").write_text(text)


def shop():
    folder = FIXTURES / "CoreData/MappingModels"
    versions = folder / "Shop.xcdatamodeld"
    full_name = function(
        variable("entityPolicy"), "fullNameWithFirst:last:", path("firstName"), path("lastName"))

    def made_by(mapping, objects):
        selector = "destinationInstancesForEntityMappingNamed:sourceInstances:"
        return function(variable("manager"), selector, constant(mapping), objects)

    output = folder / "Shop.xcmappingmodel"
    write_mapping(
        output, versions / "Shop.xcdatamodel/contents", versions / "Shop 2.xcdatamodel/contents", [
            ("Customer", "Customer", {
                "texts": {"migrationpolicyclassname": "Shop.CustomerPolicy", "name": "People"},
                "values": {
                    "fullName": full_name,
                    # Expressions that Xcode has left in the document. It does not use the second one,
                    # because it can make one for a relationship of the old entity.
                    "coupons": {"valueexpressiondata": made_by("Coupon", variable("source"))},
                    "orders": {"valueexpressiondata": made_by("DraftTo", path("orders"))},
                },
            }),
            ("Customer", "Address", {
                "values": {
                    "country": constant("Côte d'Ivoire"), "isChecked": constant(True),
                    "score": constant(2.0), "weight": constant(0.25),
                    "orders": {"sourcemappingname": "OrderToOrder"},
                },
            }),
            ("Order", "Order", {
                "texts": {"sourcefilterpredicatestring": "number > 0"},
                "info": {"why": "a number is a text now"},
                "values": {
                    "number": function(path("number"), "stringValue"),
                    "address": {
                        "sourcemappingname": "CustomerToAddress", "sourcekeypath": "$source.customer",
                    },
                },
            }),
            ("Product", "Product", {"values": {"shelf": made_by("ShelfToShelf", path("shelf"))}}),
            ("Setting", "Setting", {}),
            ("Shelf", "Shelf", {}),
            ("Note", "Memo", {"values": {"labels": {"sourcekeypath": "$source.label"}}}),
            ("Label", "Label", {"values": {"notes": {"sourcemappingname": "NoteToMemo"}}}),
            # Each has one difference that makes it another kind than a copy: the name, a parent that
            # is gone, an entity that is not abstract any more, and another hash modifier.
            ("Tag", "Badge", {}),
            ("Crate", "Crate", {}),
            ("Theme", "Theme", {}),
            ("Unit", "Unit", {}),
            ("Draft", None, {"makes_request": "0"}),
            (None, "Coupon", {}),
        ])
    subprocess.run(["xcrun", "mapc", output, folder / "Shop.cdm"], check=True)


def journal():
    folder = FIXTURES / "HelloCoreData/HelloCoreData"
    versions = folder / "Journal.xcdatamodeld"
    write_mapping(
        folder / "JournalOneToTwo.xcmappingmodel",
        versions / "Journal.xcdatamodel/contents", versions / "Journal 2.xcdatamodel/contents", [
            ("Entry", "Entry", {
                "values": {"created": path("date"), "rating": constant(4)},
            }),
            (None, "Photo", {}),
            (None, "Tag", {}),
        ])


if __name__ == "__main__":
    shop()
    journal()
