API_SOCK="/tmp/fc0.sock"
STORAGE_DISK="storage.ext4"

all: boot_crucible_network

.PHONY: boot_crucible_network


storage.ext4:
	dd if=/dev/zero of=$(STORAGE_DISK) bs=1024K count=100
	mkfs.ext4 $(STORAGE_DISK)

test_machine.log:
	touch $@

boot_crucible_network: clean storage.ext4 test_machine.log
	cargo run --bin firecracker -- --api-sock $(API_SOCK) --config-file ./scripts/crucible_network.json

boot_crucible_in_memory: clean storage.ext4 test_machine.log
	cargo run --bin firecracker -- --api-sock $(API_SOCK) --config-file ./scripts/crucible_in_memory.json

stop:
	curl --unix-socket $(API_SOCK) -i \
	    -X PUT "http://localhost/actions" \
	    -d '{ "action_type": "SendCtrlAltDel" }'

clean:
	rm -f test_machine.log
	rm -f $(API_SOCK)
	rm -f $(STORAGE_DISK)
