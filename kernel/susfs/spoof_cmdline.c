// SPDX-License-Identifier: GPL-2.0
#include <linux/module.h>
#include <linux/slab.h>
#include <linux/uaccess.h>
#include "susfs_abi.h"
#include "susfs_log.h"
#include "susfs.h"
#include "symbol_resolver.h"

#ifdef MODULE
extern char *saved_boot_config;
static char **resolve_saved_boot_config(void) { return &saved_boot_config; }
#else
static char **saved_boot_config_ptr;
static char **resolve_saved_boot_config(void)
{
	if (!saved_boot_config_ptr)
		saved_boot_config_ptr = (char **)ksu_kallsyms_lookup_name("saved_boot_config");
	return saved_boot_config_ptr;
}
#endif

static char param_bootconfig[4096];
module_param_string(bootconfig, param_bootconfig, sizeof(param_bootconfig), 0644);

static char *orig_boot_config;
static char *fake_boot_config;
static bool spoof_active;

struct retired_str {
	struct list_head list;
	char *s;
};

static LIST_HEAD(retired_strs);

static void spoof_retire(char *s)
{
	struct retired_str *r;

	if (!s)
		return;
	r = kmalloc(sizeof(*r), GFP_KERNEL);
	if (!r)
		return;
	r->s = s;
	list_add_tail(&r->list, &retired_strs);
}

static int spoof_set(const char *fake)
{
	char **slot = resolve_saved_boot_config();
	char *dup;

	if (!slot)
		return -ENOENT;
	dup = kstrdup(fake, GFP_KERNEL);
	if (!dup)
		return -ENOMEM;

	if (!spoof_active)
		orig_boot_config = *slot;
	else
		spoof_retire(fake_boot_config);

	fake_boot_config = dup;
	WRITE_ONCE(*slot, dup);
	spoof_active = true;
	return 0;
}

int susfs_spoof_cmdline_init(void)
{
	int rc;

	(void)resolve_saved_boot_config();
	if (!param_bootconfig[0]) {
		SUSFS_LOGI("spoof_cmdline: no fake bootconfig, not armed\n");
		return 0;
	}
	rc = spoof_set(param_bootconfig);
	if (rc) {
		pr_err("spoof_cmdline: set failed %d, not armed\n", rc);
		return rc;
	}
	SUSFS_LOGI("spoof_cmdline armed: %s\n", param_bootconfig);
	return 0;
}

void susfs_spoof_cmdline_exit(void)
{
	char **slot = resolve_saved_boot_config();
	if (spoof_active && slot) {
		WRITE_ONCE(*slot, orig_boot_config);
		spoof_active = false;
		orig_boot_config = NULL;
	}
	fake_boot_config = NULL;
}

void susfs_spoof_cmdline_supercall(void __user **arg)
{
	struct st_susfs_spoof_cmdline_or_bootconfig *info;
	int err;

	info = kzalloc(sizeof(*info), GFP_KERNEL);
	if (!info) {
		err = -ENOMEM;
		if (copy_to_user(&((struct st_susfs_spoof_cmdline_or_bootconfig __user *)*arg)->err,
				 &err, sizeof(err)))
			pr_warn("cmdline supercall copy_to_user failed\n");
		return;
	}
	if (copy_from_user(info, (void __user *)*arg, sizeof(*info))) {
		info->err = -EFAULT;
		goto out;
	}
	if (!info->fake_cmdline_or_bootconfig[0]) {
		info->err = -EINVAL;
		goto out;
	}
	if (!susfs_abi_path_ok(info->fake_cmdline_or_bootconfig,
			       sizeof(info->fake_cmdline_or_bootconfig))) {
		info->err = -ENAMETOOLONG;
		goto out;
	}
	info->err = spoof_set(info->fake_cmdline_or_bootconfig);
	if (!info->err)
		SUSFS_LOGI("spoof_cmdline: set fake bootconfig (supercall)\n");
out:
	if (copy_to_user(&((struct st_susfs_spoof_cmdline_or_bootconfig __user *)*arg)->err,
			 &info->err, sizeof(info->err)))
		pr_warn("cmdline supercall copy_to_user failed\n");
	kfree(info);
}
