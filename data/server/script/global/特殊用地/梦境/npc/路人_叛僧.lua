-- 梦境 路人_叛僧.lua  洗点功能NPC

Include("\\script\\missions\\clearskill\\clearhole.lua");

function main()
	-- 非法状态
	if (CSP_CheckValid() == 0) then
		CSP_WriteLog("Tiến nhập vào Đảo Tẩy Tủy một cách không bình thường. ");
		Say("GM: <color=red>Bạn không thể vào đảo Tẩy Tủy, đã bị hệ thống ghi nhớ, xin hãy đi tìm người phục vụ để chỉnh lý lại! <color> ", 1, "Rời khỏi đảo Tẩy Tủy /LeaveHere_yes")
		return -1;
	end
	
	nLevel = GetLevel();
	if (nLevel < CSP_NEEDLEVEL) then
		Talk(1, "", "Cấp của ngươi vẫn chưa đạt "..CSP_NEEDLEVEL.."Chưa thể rời khỏi đảo Tẩy Tủy. ")
		return -1;
	end

	nType = GetTask(CSP_TID_ClearType);
	if (nType == CSP_CTYPE_SKILL) then -- 只洗技能点
		local tbOpt = 
		{
			"Tẩy điểm kỹ năng /DoClearSkill",
			"Tăng điểm tiềm năng/add_prop",
			"Không tẩy /OnCancel",
			"Về việc Tẩy Tủy /Help",
			"Rời khỏi đảo Tẩy Tủy /LeaveHere",
		}
		Say("ngươi chỉ có thể tẩy <color=blue> điểm kỹ năng<color>. Có đồng ý tẩy không? ", getn(tbOpt), tbOpt)
	elseif (nType == CSP_CTYPE_PROP) then -- 只能潜能点
		local tbOpt = 
		{
			"Tẩy điểm tiềm năng/DoClearProp",
			"Tăng điểm tiềm năng/add_prop",
			"Không tẩy /OnCancel",
			"Về việc Tẩy Tủy /Help",
			"Rời khỏi đảo Tẩy Tủy /LeaveHere",
		}
		Say("Ngươi chỉ có thể tẩy <color=blue> điểm tiềm năng<color>. Có đồng ý tẩy không? ", getn(tbOpt), tbOpt)
	else -- if (nType == CSP_NEEDJEWEL_ALL) then -- 全洗(nType可能是0，或3)
		local tbOpt = 
		{
			 "Tẩy điểm kỹ năng /DoClearSkill",
			 "Tẩy điểm tiềm năng/DoClearProp", 
			 "Tăng điểm tiềm năng/add_prop", 
			 "Không tẩy /OnCancel", 
			 "Về việc Tẩy Tủy /Help", 
			 "Rời khỏi đảo Tẩy Tủy /LeaveHere"
		}
		Say("Ngươi có đồng ý tẩy tủy không? ", getn(tbOpt),tbOpt)
	end;
end

function add_prop()
	Say("Thích Minh: Ngươi muốn tăng điểm kỹ năng nào?", 4,
			"tăng sức mạnh/add_prop_str",
			"tăng Thân Pháp/add_prop_dex",
			"tăng Ngoại Công/add_prop_vit",
			"Tăng nội công/add_prop_eng")
end

function add_prop_str()
	AskClientForNumber("enter_str_num", 0, GetProp(), "Xin hãy nhập điểm số sức mạnh: ");
end

function add_prop_dex()
	AskClientForNumber("enter_dex_num", 0, GetProp(), "Xin hãy nhập điểm số thân pháp: ");
end

function add_prop_vit()
	AskClientForNumber("enter_vit_num", 0, GetProp(), "Xin hãy nhập điểm số ngoại công:");
end

function add_prop_eng()
	AskClientForNumber("enter_eng_num", 0, GetProp(), "Xin hãy nhập điểm số nội công: ");
end

function enter_str_num(n_key)
	if (n_key < 0 or n_key > GetProp()) then
		return
	end
	AddStrg(n_key);
end

function enter_dex_num(n_key)
	if (n_key < 0 or n_key > GetProp()) then
		return
	end
	AddDex(n_key);
end

function enter_vit_num(n_key)
	if (n_key < 0 or n_key > GetProp()) then
		return
	end
	AddVit(n_key);
end

function enter_eng_num(n_key)
	if (n_key < 0 or n_key > GetProp()) then
		return
	end
	AddEng(n_key);
end

function DoClearSkill()
	Say("Ngươi đồng ý Tẩy điểm kỹ năng không? ", 2, "Tẩy điểm kỹ năng /DoClearSkillCore","Không tẩy /OnCancel")
end
function DoClearSkillCore()
--	if (Pay(100000) == 0) then
--		Say("释明：对不起，每次洗髓需10万两，你身上带的钱不够。", 0)
--		return
--	end

	i = HaveMagic(210)		-- 轻功另外操作
	j = HaveMagic(400)		-- “劫富济贫”另外操作
	n = RollbackSkill()		-- 清除技能并返回所有技能点（包括轻功等特殊技能）
	x = 0
	if (i ~= -1) then x = x + i end		-- 这两句判断是排除从未学过轻功的人返回-1从而导致点数计算错误情况
	if (j ~= -1) then x = x + j end
	rollback_point = n - x			-- 把技能点当做空闲点数返还，但先扣除轻功等
	if (rollback_point + GetMagicPoint() < 0) then		-- 如果洗成了负数，则当作0（为以后多次洗点保留）
		 rollback_point = -1 * GetMagicPoint()
	end
	AddMagicPoint(rollback_point)
	if (i ~= -1) then AddMagic(210,i) end			-- 如果学过轻功则加回原有等级
	if (j ~= -1) then AddMagic(400,j) end			-- 如果学过“劫富济贫”同样处理
	Msg2Player("Tẩy Tủy thành công! ngươi đã có thể phân phối điểm "..rollback_point.." điểm kỹ năng có thể phân phối lại. ")
	Talk(1,"KickOutSelf","Tẩy Tủy thành công! ngươi đã có thể phân phối điểm "..rollback_point.." điểm kỹ năng có thể phân phối lại. ")
end;

function DoClearProp()
	Say("Ngươi đồng ý tẩy điểm tiềm năng không? ", 2, "Tẩy điểm tiềm năng/DoClearPropCore", "Không tẩy /OnCancel")
end

function DoClearPropCore()
		base_str = {35,20,25,30,20}			-- 五行人物的天生属性值
		base_dex = {25,35,25,20,15}
		base_vit = {25,20,25,30,25}
		base_eng = {15,25,25,20,40}
		player_series = GetSeries() + 1

		Utask88 = GetTask(88)
		AddStrg(base_str[player_series] - GetStrg(1) + GetByte(Utask88,1))			-- 将已分配潜能重置（task(88)是任务中直接奖励的力量、身法等）
		AddDex(base_dex[player_series] - GetDex(1) + GetByte(Utask88,2))
		AddVit(base_vit[player_series] - GetVit(1) + GetByte(Utask88,3))
		AddEng(base_eng[player_series] - GetEng(1) + GetByte(Utask88,4))
end;

function OnCancel()
end;

function Help()
	strHelp = 
	{
		"Sau khi Tẩy Tủy, ngươi có thể đi ra ngoài để đánh với mộc nhân, hoặc cả nhóm sẽ cùng đi vào sơn động để thực nghiệm chiến đấu, sau đó rời khỏi đảo mới được xem là đã hoàn thành. ",
		"Chỉ cần ngươi không rời khỏi đảo, ta sẽ giúp ngươi tẩy tủy vừa ý!",
		"Ngoài kia có Cọc gỗ (3000 Sinh lực) ;  Bao cát (10000 Sinh lực) ; Mộc nhân 30000 Sinh lực) để cho ngươi thử nghiệm hiệu quả tẩy tủy!",
		"Nếu muốn thi đấu có thể vào trong sơn động, cho dù có thất bại thì cũng không bị tổn thất gì. ",
		"Nhưng bên trong sơn động thì lại rất nhỏ nhẹp, nhiều nhất cũng chỉ chứa được 20 người, cho nên nếu như đã có đủ người thì ngươi không thể đi vào. ",
		"Nhưng bên trong sơn động thì lại rất nhỏ nhẹp, nhiều nhất cũng chỉ chứa được 20 người, cho nên nếu như đã có đủ người thì ngươi không thể đi vào. ",
		"Cuối cùng, khi nào ngươi cảm thấy điểm kỹ năng đã đủ hãy đến tìm ta, ta sẽ đưa ngươi trở về chỗ cũ "
	}
	Talk(7, "", strHelp[1], strHelp[2], strHelp[3], strHelp[4], strHelp[5], strHelp[6], strHelp[7]);
end;

function LeaveHere()
	Say("ngươi cho rằng đã Tẩy Tủy xong rồi ư? Có muốn rời khỏi không? ",2, "Muốn rời khỏi /LeaveHere2", "Để ta suy nghĩ kỹ lại xem/OnCanCel")
end

function LeaveHere2()
	Say("Rời khỏi đảo Tẩy Tủy, nếu muốn trở lại sẽ rất khó. ngươi vẫn kiên quyết rời khỏi chứ? ", 2, "ta thật sự muốn rời khỏi nơi ma quái này /LeaveHere_yes", "ta vẫn muốn ở lại /OnCanCel")
end

function LeaveHere_yes()
	W,X,Y = GetWorldPos();
	LeaveTeam()
	CSP_LeaveClearMap(W);
end
