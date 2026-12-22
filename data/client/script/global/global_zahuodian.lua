
function store_sel_extend()
	local tbOpp = { 
			"Giao dịch/yes",
			"Không giao dịch/no"		};
	local nDate = tonumber(GetLocalDate("%Y%m%d"));
	if (nDate >= 20070202 and nDate <= 20070225) then
		tinsert(tbOpp, 1, "Mua thiệp chúc Tết/BuySpringFestival07Card");
	end;
	
	if (nDate >= 20070314 and nDate <= 20070321) then
		tinsert(tbOpp, 1, "Mua Kim thạch/buy_collect_juanzhou")
	end;
	return tbOpp;
end;

function store_sel_village_extend()
	local tbOpp = {
			"Giao dịch/yes",
		"Ta đến nhận nhiệm vụ Sơ nhập/zboss",
		"Thôi không cần đâu/no",
			};
	local nDate = tonumber(GetLocalDate("%Y%m%d"));
	if (nDate >= 20070314 and nDate <= 20070321) then
		tinsert(tbOpp, 1, "Mua Kim thạch/buy_collect_juanzhou")
	end;
	return tbOpp;
end;

function BuySpringFestival07Card()
	Sale(148);
end;

function buy_collect_juanzhou()
	Sale(165);
end;