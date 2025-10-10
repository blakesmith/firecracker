API_SOCK="/tmp/fc0.sock"

all: boot_test_machine

.PHONY: boot_test_machine

boot_test_machine:
	rm -f /tmp/fc0.sock
	cargo run --bin firecracker -- --api-sock $(API_SOCK) --config-file ./scripts/test_machine.json

stop:
	curl --unix-socket $(API_SOCK) -i \
	    -X PUT "http://localhost/actions" \
	    -d '{ "action_type": "SendCtrlAltDel" }'
