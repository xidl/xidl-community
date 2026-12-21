"""Exercise the installed plugin and both generated decoders on the same JSON bytes."""

import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

from jsonschema import Draft202012Validator
from referencing import Registry, Resource


HERE = Path(__file__).resolve().parent
PROBE = HERE / "json_schema_conformance.idl"


def generate(
    output, *sources, target="json-schema", identifier=None, options=(), error=None
):
    env = os.environ.copy()
    env.pop("XIDL_JSON_SCHEMA_ID", None)
    if identifier is not None:
        env["XIDL_JSON_SCHEMA_ID"] = identifier
    result = subprocess.run(
        ["xidlc", "gen", "-o", output, *options, target, *sources],
        env=env,
        text=True,
        stderr=subprocess.PIPE,
        timeout=60,
    )
    if error is None:
        assert result.returncode == 0, result.stderr
    else:
        assert result.returncode and error in result.stderr, result.stderr


def check_schemas(directory):
    resources = {}
    for path in directory.glob("*.schema.json"):
        document = json.loads(path.read_bytes())
        assert document["$schema"] == "https://json-schema.org/draft/2020-12/schema", (
            path
        )
        Draft202012Validator.check_schema(document)
        resources[path.as_uri()] = Resource.from_contents(document)
    assert resources, f"no schemas in {directory}"

    # Resolve references offline, including recursive types and sibling files.
    registry = Registry().with_resources(resources.items())
    for uri, resource in resources.items():
        resolver = registry.resolver(uri)
        pending = [resource]
        while pending:
            schema = pending.pop()
            if isinstance(schema.contents, dict) and "$ref" in schema.contents:
                resolver.lookup(schema.contents["$ref"])
            pending.extend(schema.subresources())
    return registry


def check_compilation(directory):
    imports = directory / "imports"
    generate(imports, HERE / "app.idl")
    check_schemas(imports)
    # Compare both contracts after accounting for the relocated reference.
    generate(imports, HERE / "app.idl", target="openapi")

    def read(name):
        return json.loads((imports / name).read_bytes())

    components = read("openapi_app.json")["components"]["schemas"]
    components["Basket"]["properties"]["item"]["$ref"] = (
        "models.current.schema.json#/$defs/demo.Item"
    )
    assert read("app.schema.json")["$defs"] == components
    for member in ("previous", "current"):
        model = read(f"models.{member}.schema.json")
        api = read(f"openapi_models.{member}.json")
        assert model["$defs"] == {
            "demo.Item": api["components"]["schemas"][f"{member}.demo.Item"]
        }

    for sources, hint in [
        ([HERE / "app.idl"], "imported unit 'models'"),
        ([HERE / "models.idl", PROBE], "single input unit"),
    ]:
        rejected = directory / "rejected"
        generate(rejected, *sources, identifier="urn:example:doc", error=hint)
        assert not list(rejected.glob("*.schema.json"))

    source = directory / "versioned.idl"
    source.write_text("""
        @version enum Releases { old, @rename("版本 +/%;=") current };
        module business { struct Item { string id; }; };
    """)
    selected = directory / "selected"
    generate(
        selected,
        source,
        identifier="https://example.org/{version}",
        options=("--api-version", "版本 +/%;="),
    )
    check_schemas(selected)
    (path,) = selected.glob("*.schema.json")
    assert path.name == "versioned.current.schema.json"
    doc = json.loads(path.read_bytes())
    assert doc["$id"] == "https://example.org/%E7%89%88%E6%9C%AC%20%2B%2F%25%3B%3D"
    assert "business.Item" in doc["$defs"]


def decode(directory, command, samples):
    result = subprocess.run(
        [*command, *samples],
        cwd=directory,
        check=True,
        timeout=600,
        stdout=subprocess.PIPE,
        text=True,
    )
    outcomes = {}
    for line in result.stdout.splitlines():
        verdict, path = line.split(" ", 1)
        assert verdict in {"accept", "reject"} and Path(path) not in outcomes, line
        outcomes[Path(path)] = verdict == "accept"
    assert outcomes.keys() == samples.keys(), result.stdout
    return outcomes


def compare_decoders(directory):
    generate(directory, PROBE)
    registry = check_schemas(directory)
    schema = directory / f"{PROBE.stem}.schema.json"
    validator = Draft202012Validator(
        {"$ref": f"{schema.as_uri()}#/$defs/Probe"}, registry=registry
    )
    expected = {}
    for group in ("valid", "invalid"):
        files = sorted((HERE / "samples" / group).glob("*.json"))
        assert files, f"no {group} samples"
        expected.update((path, group == "valid") for path in files)
    for path, valid in expected.items():
        assert validator.is_valid(json.loads(path.read_bytes())) == valid, path

    # Each decoder reads the original files to preserve integer token precision.
    rust = shutil.copytree(HERE / "rust", directory / "rust")
    ts = shutil.copytree(HERE / "ts", directory / "ts")
    generate(rust / "src", PROBE, target="rust")
    generate(ts, PROBE, target="typescript")
    subprocess.run(
        ["npm", "install", "--ignore-scripts", "--no-audit", "--no-fund"],
        cwd=ts,
        check=True,
        timeout=120,
    )
    subprocess.run(
        ["node", "node_modules/typescript/bin/tsc", "--noEmit"],
        cwd=ts,
        check=True,
        timeout=120,
    )
    outcomes = {
        "Zod": decode(ts, ["node", "--import", "tsx", "decode.ts"], expected),
        "Rust": decode(
            rust, [os.environ.get("CARGO", "cargo"), "run", "--quiet", "--"], expected
        ),
    }
    # Published 0.117.0 drops string<N> in both decoders. Require full agreement
    # when updating xidlc and the runtimes to a release containing this fix:
    # https://github.com/xidl/xidl/commit/17b1b938c8e38d48acdf1c5dbf1b435532ad3dbf
    for name, results in outcomes.items():
        mismatches = {
            path.relative_to(HERE / "samples")
            for path in expected
            if results[path] != expected[path]
        }
        assert mismatches == {Path("invalid/three_scalars.json")}, (name, mismatches)
        print(f"{name} 0.117.0 accepts the known overlong string in {mismatches.pop()}")
    print(f"Validated {len(expected)} samples with Draft 2020-12, Rust and Zod")


if __name__ == "__main__":
    with TemporaryDirectory() as temp:
        check_compilation(Path(temp))
        compare_decoders(Path(temp))
