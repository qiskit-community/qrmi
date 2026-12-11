"""Unit tests for Config loading."""

import json

import pytest
from qrmi import Config, ConfigError


def _write(tmp_path, immutable_keys):
    path = tmp_path / "qrmi_config.json"
    path.write_text(
        json.dumps(
            {
                "resources": [
                    {
                        "name": "r",
                        "type": "pasqal-local",
                        "environment": {"QRMI_PASQAL_LOCAL_URL": "http://x"},
                        "immutable_keys": immutable_keys,
                    }
                ]
            }
        )
    )
    return str(path)


def test_immutable_keys_exposed(tmp_path):
    """ResourceDef.immutable_keys returns the keys listed in the config file."""
    path = _write(tmp_path, ["QRMI_PASQAL_LOCAL_URL"])
    assert Config.load(path).resource_map["r"].immutable_keys == [
        "QRMI_PASQAL_LOCAL_URL"
    ]


def test_immutable_key_without_value_raises(tmp_path):
    """Loading fails when an immutable key has no value in environment."""
    path = _write(tmp_path, ["QRMI_SECURITY_PARAM"])
    with pytest.raises(ConfigError, match="QRMI_SECURITY_PARAM"):
        Config.load(path)
