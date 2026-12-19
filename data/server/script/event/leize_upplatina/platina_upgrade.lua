Include("\\script\\event\\leize_upplatina\\platina_head.lua");
Include("\\script\\lib\\basic.lua");
local nOpenLevel = 7
function platina_main()
	local aryDescribe = {
	"<dec><npc>Trước kia, ta từng giúp quan phủ dùng các <color=yellow>mảnh Bổ Thiên Thạch<color> để chế tạo ra thần binh lợi khí. Nếu như <sex> có thể tìm ra<color=yellow>mảnh Bổ Thiên Thạch<color> này, ta có thể giúp ngươi chế tạo trang bị Bạch Kim, nhất định không thể thiếu vật liệu này.",
	"Ta muốn thăng cấp cho trang bị Bạch Kim này/upgrade_paltinaequip",
	"Ta muốn chế tạo trang bị Hoàng Kim thành trang bị Bạch Kim/upgrade_goldformplatina",
	"Cách thu thập mảnh Bổ Thiên Thạch/about_aerolite",
	"Trang bị Bạch Kim là gì/about_platina",
	"Để ta suy nghĩ kỹ lại xem/no",
	};
	CreateTaskSay(aryDescribe);
end;

----将黄金装备打造成白金装备
function upgrade_goldformplatina()
	CreateTaskSay({
		"<dec><npc>Thông thường trang bị hoàng kim nâng cấp thành bạch kim cần những nguyên liệu: Lôi Trạch Chùy và 1000 vạn ngân lượng. Nếu như muốn gia tăng tất cả võ công với đẳng cấp trang bị hoàng kim, do vì đây là nguyên liệu đặc biệt, muốn luyện thành cần phải có  một lò đặc biệt. Nghe đồn thiên hạ chỉ có Hỗn Độn Đỉnh mới có thể chịu nhiệt độ cao được.<enter>Nếu như muốn biết trang bị nâng cấp  thành bạch kim có thuộc tính như thế nào cứ việc đưa trang bị hoàng kim cho ta thì sẽ biết ngay!",
		"Ta muốn xem thuộc tính của trang bị Bạch Kim sau khi nâng cấp từ trang bị Hoàng Kim này./want_upgoldeq_preview",
		"Có thể giúp ta chế tạo trang bị này thành trang bị Bạch Kim được không?/want_upgoldeq",
		"ta nghĩ lại xem /no"
	});
end;

function want_upgoldeq_preview()
	GiveItemUI("Xem qua chế tạo trang bị Bạch Kim", "Đặt trang bị Hoàng Kim muốn chế tạo vào hộp đựng vật phẩm.", "do_upgoldeq_preview", "no",1);
end;

function want_upgoldeq()
	GiveItemUI("Chế tạo trang bị Bạch Kim", "Muốn nâng cấp trang bị hoàng kim nào thì chỉ cần bỏ tất cả những nguyên liệu vào bên dưới đồng  thời cần 1000 vạn.", "do_upgoldeq_process", "no",1);
end;

function do_upgoldeq_process(nItemCount)
	do_upgradeequip_process(nItemCount, 1, 0);
end;

function do_upgoldeq_preview(nItemCount)
	if (nItemCount == 0) then
		CreateTaskSay({"<dec><npc>Ngươi không mang trang bị Hoàng Kim đến đây, ta làm sao giúp ngươi xem trang bị Bạch Kim hoàn thành sẽ như thế nào? Hãy yên tâm, ta sẽ không làm tổn hại gì đến trang bị của ngươi đâu.", "Để ta đặt lại vậy./want_upgoldeq_preview", "Lúc khác quay lại./no"});
		return 0;
	elseif (nItemCount > 1) then
		CreateTaskSay({"<dec><npc>Chỉ cần đặt vào trang bị Hoàng Kim muốn chế tạo là được rồi, những thứ khác ta không cần.", "Ha ha, đại hiệp cũng có lúc bất cẩn, để ta đặt vào lại./want_upgoldeq_preview", "Để ta sắp lại hành trang đã/no"});
		return 0;
	end;
	local nComposeEntryIdx = 0;
	local nCurItemIdx = GetGiveItemUnit(nItemCount);
	local nCurItemName = GetItemName(nCurItemIdx);
	local nCurItemQuality = GetItemQuality(nCurItemIdx);
	local tbCurItemProp = pack(GetItemProp(nCurItemIdx));
	if (nCurItemQuality == 1) then
		if (tbCurItemProp[1] ~= 0) then
			CreateTaskSay({"<dec><npc>Chỉ cần đặt vào trang bị Hoàng Kim muốn chế tạo là được rồi, những thứ khác ta không cần.", "Ha ha, đại hiệp cũng có lúc bất cẩn, để ta đặt vào lại./want_upgoldeq_preview", "Để ta sắp lại hành trang đã/no"});
			return 0;
		end;
		for szkey, tbPlatinaData in TB_PLATINAEQ_GOLDEQ do
			if (tbPlatinaData[2] == GetGlodEqIndex(nCurItemIdx)) then
				nComposeEntryIdx = szkey;
				break
			end;
		end;
	end;
	if (nCurItemQuality == 4) then
		CreateTaskSay(	{	"<dec><npc>Trang bị <color=yellow>"..GetItemName(nCurItemIdx).."<color> đã được chế tạo thành trang bị Bạch Kim rồi.",
							"Chế tạo trang bị Hoàng Kim khác./want_upgoldeq_preview",
							"Thật ngại quá, ta sẽ quay lại sau./no"	}	);
		return
	elseif (nComposeEntryIdx == 0) then
		CreateTaskSay(	{	"<dec><npc>Thật đáng tiếc, khả năng của ta có hạn, không thể giúp được cho ngươi<color=yellow>"..GetItemName(nCurItemIdx).."<color>Trang bị Hoàng Kim này đã được chế tạo thành trang bị Bạch Kim rồi.",
							"Chế tạo trang bị Hoàng Kim khác./want_upgoldeq_preview",
							"Thật ngại quá, ta sẽ quay lại sau./no"	}	);
		return
	end
	
	local tbPlatinaMagicAttrib = pack(PreviewPlatinaFromGold(nCurItemIdx));
	local tbGoldMagicAttrib = getItemAllMagicList(nCurItemIdx);
	local szItemDesc = "";
	for i = 1, getn(tbPlatinaMagicAttrib) do
		if (tbGoldMagicAttrib[i][1] == tbPlatinaMagicAttrib[i][1] and tbGoldMagicAttrib[i][2] ~= tbPlatinaMagicAttrib[i][2]) then
					local szD = (tbPlatinaMagicAttrib[i][2]-tbGoldMagicAttrib[i][2]);
					if (szD > 0) then
						szD = "(+"..szD..")";
					else
						szD = "("..szD..")";
					end;
					szItemDesc = szItemDesc.."<color=yellow>"..GetItemMagicDesc(unpack(tbPlatinaMagicAttrib[i])).."<color><color=red>"..szD.."<color><enter>";
				else
					szItemDesc = szItemDesc.."<color=green>"..GetItemMagicDesc(unpack(tbPlatinaMagicAttrib[i])).."<color><enter>";
				end;
	end;
	CreateTaskSay({"<dec><npc>Trang bị Bạch Kim hoàn thành là <color=yellow>"..TB_PLATINAEQ_GOLDEQ[nComposeEntryIdx][4]..", thuộc tính như sau: <enter>"..szItemDesc,
	"Giúp ta xem trang bị Bạch Kim hoàn thành từ những trang bị khác sẽ như thế nào./want_upgoldeq_preview",
	"Có thể giúp ta chế tạo trang bị này thành trang bị Bạch Kim được không/want_upgoldeq",
	"Ta biết rồi, xin đa tạ./no"});
end;
----白金装备升级
function upgrade_paltinaequip()
	CreateTaskSay({
		"<dec><npc>Thăng cấp thành trang bị Bạch Kim yêu cầu những vật liệu sau: 1 mảnh <color=yellow>Bổ Thiên Thạch (trung)<color> và 1000 vạn lượng. Có thể dùng điểm vinh dự để đổi mảnh Bổ Thiên Thạch, ngươi đã chuẩn bị sẵn sàng rồi, chúng ta có thể bắt đầu.<enter><color=red>Thăng cấp trang bị Bạch Kim sẽ có rủi ro nhất định, nếu như thất bại thì những vật liệu và 1000 vạn sẽ bị mất.<color><enter>Nếu ngươi muốn biết thuộc tính trang bị Bạch Kim hoàn thành như thế nào có thể mang trang bị Hoàng Kim đến đây cho ta xem thử.",
		"Ta muốn xem thuộc tính trang bị Bạch Kim hoàn thành./#want_upplatinaeq(1)",
		"Có thể giúp ta thăng cấp trang bị này không/#want_upplatinaeq(0)",
		"ta nghĩ lại xem /no"
	});
end;

function want_upplatinaeq(bPreview)
	if (bPreview == 1) then
		GiveItemUI("Xem quá trình thăng cấp trang bị Bạch Kim", "Hãy đặt trang bị Bạch Kim muốn thăng cấp và mảnh Bổ Thiên Thạch vào hộp vật phẩm.", "do_upplatinaeq_preview", "no",1);
	else
		GiveItemUI("Thăng cấp trang bị Bạch Kim", "Hãy đặt trang bị Bạch Kim muốn thăng cấp và mảnh Bổ Thiên Thạch vào hộp vật phẩm, thăng cấp tiêu tốn 1000 vạn lượng.", "do_upplatinaeq_process", "no",1);
	end;
end;

function do_upplatinaeq_preview(nItemCount)
	do_upgradeequip_process(nItemCount, 3, 1);
end;

function do_upplatinaeq_process(nItemCount)
	do_upgradeequip_process(nItemCount, 3, 0);
end;

function do_upgradeequip_process(nItemCount, nStep, bPreview)
	local nComposeEntryIdx = 0;
	local nEquipIndex = 0;
	local nEquipItemIdx = 0;
	local nSrcItemValueSum = 0;
	local nUpGradeProb = 0;
	
	local nItemBindState;	--原料黄金的绑定状态
	--local nItemLockState = 0;   --原料的锁魂状态
	local tb_enhanceitem_count = {};
	local tb_tempUpgrade = tbUpGradeProcess[nStep];
	local szContinueFunc = tb_tempUpgrade.szContinueFunc;
	
--	if (bPreview ~= 1) then
--		szContinueFunc = "#"..szContinueFunc.."(0)";
--	else
--		szContinueFunc = "#"..szContinueFunc.."(1)";
--	end
	
	-- 校验物品是否匹配
	for i = 1, nItemCount do
		local nCurItemIdx = GetGiveItemUnit(i);
		local nCurItemName = GetItemName(nCurItemIdx);
		local nCurItemQuality = GetItemQuality(nCurItemIdx);
		local nExpiredTime = ITEM_GetExpiredTime(nCurItemIdx);
		local tbCurItemProp = pack(GetItemProp(nCurItemIdx));
		local nCurItemValue = 0;
		if (nCurItemQuality == tb_tempUpgrade.nItemQuality) then
			--如果不是装备(可能是损坏装备)
			if (tbCurItemProp[1] ~= 0) then
				CreateTaskSay(	{	szErrorMsg,
					"Ha ha, đại hiệp cũng có lúc bất cẩn, để ta đặt vào lại./".."#"..szContinueFunc.."("..bPreview..")",
					"Thật ngại quá, ta sẽ quay lại sau./no"	}	);
				return
			end
			if (nExpiredTime > 0) then -- 有保质期的装备，不能！
				CreateTaskSay(	{	"<dec><npc>Trang bị có <color=fire>thời hạn sử dụng<color> thì không thể rèn được.",
									"Thật là thứ lỗi, ta lại bỏ nhầm nữa rồi. Một lúc sau quay lại nhé/cancel"	}	);
				return
			end
			if (nComposeEntryIdx ~= 0) then
				CreateTaskSay(	{	"<dec><npc>Rốt cuộc ngươi muốn chế tạo trang bị Hoàng Kim nào? Ta không hoa mắt chứ?",
									"Ha ha, đại hiệp cũng có lúc bất cẩn, để ta đặt vào lại./".."#"..szContinueFunc.."("..bPreview..")",
									"Thật ngại quá, ta sẽ quay lại sau./no"	}	);
				return
			end
			
			local szcurEqGold = getglobal(tb_tempUpgrade.szGetEquipIDFunc)(nCurItemIdx);
			
			for szkey, tb_item in TB_PLATINAEQ_GOLDEQ do
			
				if (szkey == szcurEqGold) then
					nComposeEntryIdx = szkey;
					nEquipIndex = nCurItemIdx;
					if (nStep == 1 and tb_item[5] and tb_item[5] == 1) then
						tb_tempUpgrade = tbUpGradeProcess[4];
					end
					break;
				end
			end
			
			if (nComposeEntryIdx == 0) then
				CreateTaskSay(	{	"<dec><npc>Thật ngại quá, khả năng ta hiện giờ không giúp được gì cho ngươi<color=yellow>"..GetItemName(nCurItemIdx).."<color>.",
									"Thử món trang bị khác/".."#"..szContinueFunc.."("..bPreview..")",
									"Thật ngại quá, ta sẽ quay lại sau./no"	}	);
				return
			end
			
			if (tb_tempUpgrade.nItemQuality == 4 and GetPlatinaLevel(nCurItemIdx) >= %nOpenLevel) then
				CreateTaskSay(	{"<dec><npc>Với sức hiện tại của ta chỉ có thể giúp ngươi cường hóa trang bị này đến cấp này thôi, nhưng mà sau này ta có thể giúp ngươi tu luyện tiếp. Cứ tin ta đi rồi sẽ có một ngày ta sẽ giúp ngươi cường hóa món đồ này lên, đến lúc đó ngươi hãy quay lại gặp ta nhé!",
									"Thử món trang bị khác/".."#"..szContinueFunc.."("..bPreview..")",
									"Thật ngại quá, ta sẽ quay lại sau./cancel"	}	);
				return
			end;
			if (tb_tempUpgrade.nItemQuality == 4 and GetPlatinaLevel(nCurItemIdx) >= 10) then
				CreateTaskSay(	{	"<dec><npc>Trang bị này đã đạt đẳng cấp cao nhất, không cần phải thăng cấp nữa.",
									"Thử món trang bị khác/".."#"..szContinueFunc.."("..bPreview..")",
									"Thật ngại quá, ta sẽ quay lại sau./no"	}	);
				return
			end;
			
			nEquipItemIdx = nCurItemIdx;
			nCurItemValue = 0;
			nItemBindState = GetItemBindState(nCurItemIdx)	--获取绑定状态
		end
	end
	
	for szkey, tb_item in tb_tempUpgrade.tbUpItemList do
		tb_enhanceitem_count[szkey] = {};
		tb_enhanceitem_count[szkey][1] = 0;
	end;
	
	for i = 1, nItemCount do
		local nCurItemIdx = GetGiveItemUnit(i);
		local nCurItemName = GetItemName(nCurItemIdx);
		local nCurItemQuality = GetItemQuality(nCurItemIdx);
		local tbCurItemProp = pack(GetItemProp(nCurItemIdx));
		local nCurItemValue = 0;
		if (nCurItemQuality ~= tb_tempUpgrade.nItemQuality) then
			local szItemKey = tbCurItemProp[1]..","..tbCurItemProp[2]..","..tbCurItemProp[3];
			if (tb_tempUpgrade.tbUpItemList[szItemKey] == nil) then
				CreateTaskSay(	{	tb_tempUpgrade.szErrorMsg,
									"Ha ha, đại hiệp cũng có lúc bất cẩn, để ta đặt vào lại./".."#"..szContinueFunc.."("..bPreview..")",
									"Thật ngại quá, ta sẽ quay lại sau./no"	}	);
				return
			end
			if (tb_tempUpgrade.tbUpItemList[szItemKey][3] ~= -1) then
				if (tbCurItemProp[4] ~= tb_tempUpgrade.tbUpItemList[szItemKey][3]) then
					CreateTaskSay(	{	"<dec><npc>Đẳng cấp của trang bị"..GetItemName(nCurItemIdx).." này dường như không đúng.",
									"Ha ha, đại hiệp cũng có lúc bất cẩn, để ta đặt vào lại./".."#"..szContinueFunc.."("..bPreview..")",
									"Thật ngại quá, ta sẽ quay lại sau./no"	}	);
					return
				end;
			end;
			nCurItemValue = tb_tempUpgrade.tbUpItemList[szItemKey][1];
			tb_enhanceitem_count[szItemKey][1] = tb_enhanceitem_count[szItemKey][1] + GetItemStackCount(nCurItemIdx);
			tb_enhanceitem_count[szItemKey][2] = nCurItemName;
			if (tb_tempUpgrade.tbUpItemList[szItemKey][4] == nil) then
				nSrcItemValueSum = nSrcItemValueSum + nCurItemValue;
			end
		end
	end
	if (nComposeEntryIdx == 0) then
		CreateTaskSay(	{	"<dec><npc>Nếu muốn ta giúp ngươi, hãy giao trang bị đó cho ta.",
							"Ha ha, đại hiệp cũng có lúc bất cẩn, để ta đặt vào lại./".."#"..szContinueFunc.."("..bPreview..")",
							"Thật ngại quá, ta sẽ quay lại sau./no"	}	);
		return
	end
	
	local tbBeidoujuan = 
	{
		[6] = "Bắc đẩu luyện kim thuật (Quyển 1)", [7] = "Bắc đẩu luyện kim thuật (Quyển 2)", [8] = "Bắc đẩu luyện kim thuật (Quyển 3)", [9] = "Bắc đẩu luyện kim thuật (Quyển 4)"
	};
	local PLevel = GetPlatinaLevel(nEquipItemIdx);
	if (nStep == 3 and bPreview == 0) then
		for szkey, tb_item in tb_tempUpgrade.tbUpItemList do
			if (tb_item[4]) then
				if (PLevel == tb_item[4] and tb_enhanceitem_count[szkey][1] ~= tb_item[1] or (PLevel ~= tb_item[4] and tb_enhanceitem_count[szkey][1] ~= 0)) then
					local szErrorMsg = "";
					if (PLevel < 6) then
						szErrorMsg = "<dec><npc> Chế tạo trang bị này không cần bắc đẩu luyện kim thuật";
					else
						szErrorMsg = "<dec><npc>Chế tạo trang bị này chỉ cần <color=yellow>1"..tbBeidoujuan[GetPlatinaLevel(nEquipItemIdx)].."<color>, đặt nhiều quá sẽ thiệt thòi cho ngươi, nhưng ít quá thì ta không chế tạo được.";
					end
					CreateTaskSay({szErrorMsg,
									"Để ta thử lại./".."#"..szContinueFunc.."("..bPreview..")",
									"Thật ngại quá, ta sẽ quay lại sau./no"	}	);
					return
				end
			end
		end
	end
	if (nStep == 1) then
		for szkey, tb_item in tb_tempUpgrade.tbUpItemList do
			if (tb_enhanceitem_count[szkey][1] ~= tb_tempUpgrade.tbUpItemList[szkey][1]) then
				CreateTaskSay(	{	"<dec><npc>Muốn chế tạo trang bị này, tối thiểu ta cũng cần <color=yellow>"..tb_tempUpgrade.tbUpItemList[szkey][1].."cái"..tb_tempUpgrade.tbUpItemList[szkey][2].."<color>, đặt nhiều quá sẽ thiệt thòi cho ngươi, nhưng ít quá thì ta không chế tạo được.",
										"Để ta thử lại./".."#"..szContinueFunc.."("..bPreview..")",
										"Thật ngại quá, ta sẽ quay lại sau./no"	}	);
				return
			end
		end
		nUpGradeProb = 1;
	else
	
		nUpGradeProb = nSrcItemValueSum / (TB_PLATINAEQ_GOLDEQ[nComposeEntryIdx][3] * TB_PLATINAEQ_UPGRADERATE[GetPlatinaLevel(nEquipItemIdx)]);
		
		if (nUpGradeProb >= 1) then
			nUpGradeProb = 1;
		elseif (nUpGradeProb >= 0.9999) then
			nUpGradeProb = 0.9999;
		end;
		if (bPreview == 1) then
			local szItemDesc = format("<dec><npc>Theo kinh nghiệm của ta, trang bị Bạch Kim này có xác suất <color=yellow>%5.2f%%<color> nâng lên 1 cấp, thuộc tính như sau:  <enter>", nUpGradeProb*100);
			
			local tbNextPlatinaMagicAttrib = pack(PreviewPlatinaUpgrade(nEquipIndex));
			
			local tbCurPlatinaMagicAttrib = getItemAllMagicList(nEquipIndex);
			
			for i = 1, getn(tbNextPlatinaMagicAttrib) do
				if (tbCurPlatinaMagicAttrib[i][1] == tbNextPlatinaMagicAttrib[i][1] and tbCurPlatinaMagicAttrib[i][2] ~= tbNextPlatinaMagicAttrib[i][2]) then
					local szD = (tbNextPlatinaMagicAttrib[i][2]-tbCurPlatinaMagicAttrib[i][2]);
					if (szD > 0) then
						szD = "(+"..szD..")";
					else
						szD = "("..szD..")";
					end;
					szItemDesc = szItemDesc.."<color=yellow>"..GetItemMagicDesc(unpack(tbNextPlatinaMagicAttrib[i])).."<color><color=red>"..szD.."<color><enter>";
				else
					szItemDesc = szItemDesc.."<color=green>"..GetItemMagicDesc(unpack(tbNextPlatinaMagicAttrib[i])).."<color><enter>";
				end;
			end;
			CreateTaskSay({szItemDesc,
								"Giúp ta xem trang bị Bạch Kim hoàn thành từ những trang bị khác sẽ như thế nào./".."#"..szContinueFunc.."("..bPreview..")",
								"Có thể giúp ta chế tạo trang bị này thành trang bị Bạch Kim được không/".."#"..szContinueFunc.."(0)",
								"Ta biết rồi, xin đa tạ./no"});
			return
		end;
	end;
	
--	nItemLockState = GetLockItemState(nEquipItemIdx)  --获取锁魂状态
--	if (nItemLockState == 1) then	--锁魂
--        	local bOwner = IsLockItemOwner(nEquipItemIdx)
--		if (bOwner == 0) then
--			CreateTaskSay({"<dec><npc>升级的物品存在锁魂物品，锁魂物品在锁魂状态下，只允许物品归属人升级。", "知道了/cancel"});
--            		return
--            	end
--	elseif (nItemLockState == 2) then	--解魂
--			CreateTaskSay({"<dec><npc>升级的物品存在锁魂物品，锁魂物品在解魂状态下，禁止升级。", "知道了/cancel"});
--        		return	
--	end
	
	if (GetCash() < 10000000) then
		CreateTaskSay({"<dec><npc>Ngươi không mang theo chi phí chế tạo <color=yellow>1000 vạn<color> lượng.", "Ta biết rồi, để ta chuẩn bị đã/no"});
		return
	end;
	Pay(10000000);
	
	-- 删原料
	for i = 1, nItemCount do
		if (GetGiveItemUnit(i) ~= nEquipItemIdx and RemoveItemByIndex(GetGiveItemUnit(i)) ~= 1) then
			WriteLog("[Task nâng cấp trang bị Bạch Kim ERROR!!]"..GetLocalDate("%Y-%m-%d %H:%M:%S").."\t"..GetAccount().."\t"..GetName().."\t Xóa vật phẩm thất bại\t"..GetItemName(GetGiveItemUnit(i)));
			return
		end
	end
	if (random() > nUpGradeProb) then
		CreateTaskSay({"<dec><npc>Nâng cấp trang bị Bạch Kim thất bại, bị mất đi vật liệu chế tạo và 1000 vạn lượng.", "Ta sẽ quay lại sau/no"});
		Msg2Player("Nâng cấp trang bị Bạch Kim thất bại, bị mất đi vật liệu chế tạo và 1000 vạn lượng.");
		WriteLog("[Task nâng cấp trang bị Bạch Kim FAIL!!]"..GetLocalDate("%Y-%m-%d %H:%M:%S").."\t"..GetAccount().."\t"..GetName().."\t Giá trị lượng không đủ, xác suất là"..nUpGradeProb);
		return
	end;
	
	local szLog = "tiêu hao \t"..GetItemName(nEquipItemIdx).."1 \t";
	local szBeforeItemInfo = getItemInfo(nEquipItemIdx);	--获得升级前的详细信息
	
	local nSuccess = getglobal(tb_tempUpgrade.szDoProcessFunc)(nEquipItemIdx);
	for szkey, tb_temp in tb_enhanceitem_count do
		if (tb_temp[2]) then
			szLog = szLog..tb_temp[2]..":"..tb_temp[1].." \t"
		end;
	end;
	
	local nItemLevel = GetPlatinaLevel(nEquipItemIdx);
	if nSuccess > 0 then
		if (nItemBindState ~= 0) then
			--BindItem(nEquipItemIdx);
			SetItemBindState(nEquipItemIdx, nItemBindState)
		end;
		local szBehindItemInfo = getItemInfo(nEquipItemIdx);--获得升级后的详细信息
		CreateTaskSay({"<dec><npc>Nâng cấp trang bị Bạch Kim thành công, nhận được 1 trang bị Bạch Kim <color=yellow>"..TB_PLATINAEQ_GOLDEQ[nComposeEntryIdx][4].."<color>, cấp"..nItemLevel..".", "Ta sẽ quay lại sau/no"});
		Msg2Player("Nâng cấp trang bị Bạch Kim thành công, đẳng cấp là"..nItemLevel.."trang bị Bạch Kim:"..TB_PLATINAEQ_GOLDEQ[nComposeEntryIdx][4]);
		WriteLog("[Task nâng cấp trang bị Bạch Kim SUCCESS!!]"..GetLocalDate("%Y-%m-%d %H:%M:%S").."\t"..GetAccount().."\t"..GetName().."\t nhận được trang bị Bạch Kim"..TB_PLATINAEQ_GOLDEQ[nComposeEntryIdx][4].."\t"..szLog);
		writeRecoinLog("[Nguyên liệu nâng cấp trang bị Bạch Kim]", szBeforeItemInfo);
		writeRecoinLog("[Kết quả nâng cấp trang bị Bạch Kim]", szBehindItemInfo);
	else
		WriteLog("[Task nâng cấp trang bị Bạch Kim ERROR!!]"..GetLocalDate("%Y-%m-%d %H:%M:%S").."\t"..GetAccount().."\t"..GetName().."\t Nhận được trang bị Bạch Kim thất bại \t"..szLog);
		writeRecoinLog("[Nguyên liệu nâng cấp trang bị Bạch Kim]", szBeforeItemInfo);
	end;
end;
----将黄金装备打造成白金装备 END


function getItemAllMagicList(nItemIdx)
	local tb_magic = {};
	for i = 1, 6 do
		tb_magic[getn(tb_magic) + 1] = pack(GetItemMagicAttrib(nItemIdx, i));
	end;
	return tb_magic;
end;

function about_aerolite()
	CreateTaskSay({
		"mảnh Bổ Thiên Thạch là bảo vật của trời đất, chốn nhân gian khó tìm. Tuy nhiên, ngươi có thể đến  <color=yellow>Sứ giả liên đấu<color> hỏi xem thế nào, nếu ngươi có <color=yellow>Điểm vinh dự<color> thì có thể mua được. Cũng có thể ghé vào <color=yellow>Kỳ Trân Các<color> xem thử.",
		"Ta biết rồi!/no",
	});
end;

function about_platina()
	CreateTaskSay({"<dec><npc>Thuộc tính của trang bị Bạch Kim sẽ do thuộc tính của trang bị Hoàng Kim chế tạo quyết định. Thuộc tính trang bị Hoàng Kim càng tốt thì trang bị Bạch Kim tạo thành sẽ càng tốt. Nếu không hài lòng với trang bị Hoàng Kim hiện tại, ta kiến nghị hãy tìm trang bị Hoàng Kim khác.", "Kết thúc đối thoại/no"});
end;
