API_SOCK="/tmp/fc0.sock"

all: boot_crucible_network

.PHONY: boot_crucible_network


test_machine.log:
	touch $@

boot_crucible_network: clean test_machine.log
	cargo run --bin firecracker -- --api-sock $(API_SOCK) --config-file ./scripts/crucible_network.json

boot_crucible_in_memory: clean test_machine.log
	cargo run --bin firecracker -- --api-sock $(API_SOCK) --config-file ./scripts/crucible_in_memory.json

stop:
	curl --unix-socket $(API_SOCK) -i \
	    -X PUT "http://localhost/actions" \
	    -d '{ "action_type": "SendCtrlAltDel" }'

clean:
	rm -f test_machine.log
	rm -f $(API_SOCK)
